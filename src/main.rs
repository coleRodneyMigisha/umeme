//! The `umeme` command line. Every subcommand is a thin layer over the library in src/lib.rs.

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;
use umeme::{actions, battery, config, guard, history, pause, unix_now};

#[derive(Parser)]
#[command(name = "umeme", version, about = "Battery and power-cut guard")]
struct Cli {
    /// Where to read power supplies from (tests point this at a fake folder).
    #[arg(long, global = true, default_value = battery::DEFAULT_SYSFS)]
    sysfs: PathBuf,
    /// Config file (default: ~/.config/umeme/config.toml).
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    /// Folder for the database and pause file (default: ~/.local/share/umeme).
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show the battery now, the learnt drain rate and the time left.
    Status,
    /// Take ONE reading and store it in the history database.
    Record,
    /// Show a summary per day.
    History {
        #[arg(long, default_value_t = 7)]
        days: u64,
    },
    /// Watch the battery forever (this is what the systemd service runs).
    Run {
        /// Print the actions instead of doing them.
        #[arg(long)]
        dry_run: bool,
        /// Stop after this many readings (for testing; default: never stop).
        #[arg(long)]
        max_readings: Option<u64>,
    },
    /// Switch the actions off for a while, e.g. `umeme pause 30m`.
    Pause { duration: String },
    /// End a pause now.
    Resume,
    /// Print the default config file (save it with `umeme init-config > ~/.config/umeme/config.toml`).
    InitConfig,
    /// Show charger plug/unplug times recorded by the umeme_ac kernel module (day 4).
    Events {
        #[arg(long, default_value = "/proc/umeme_events")]
        file: PathBuf
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg_path = cli.config.clone().unwrap_or_else(config::default_config_path);
    let data_dir = cli.data_dir.clone().unwrap_or_else(config::default_data_dir);
    let db_path = data_dir.join("history.sqlite");
    let pause_file = data_dir.join("paused_until");

    match cli.command {
        Cmd::InitConfig => print!("{}", config::Config::default_toml()),
        Cmd::Status => {
            let cfg = config::Config::load(&cfg_path)?;
            let r = battery::read(&cli.sysfs)?;
            println!("battery   {}% {}", r.capacity, r.status.as_str());
            println!("charger   {}", if r.ac_online { "plugged in" } else { "unplugged" });
            if let Some(m) = r.kernel_minutes_left() {
                println!("kernel    {} left (from current_now / power_now)", fmt_minutes(m));
            }
            let conn = history::open(&db_path)?;
            match history::drain_rate_per_hour(&conn, unix_now(), cfg.learn_hours)? {
                Some(rate) => {
                    println!("learnt    {rate:.1}% per hour on battery");
                    println!("predict   {} left at that rate", fmt_minutes(history::predict_minutes(r.capacity, rate)));
                }
                None => println!("learnt    not enough history yet (run the service for a while on battery)"),
            }
            println!("levels    warn {}% / save {}% / suspend {}%", cfg.warn_percent, cfg.save_percent, cfg.suspend_percent);
            if let Some(left) = pause::remaining(&pause_file, unix_now()) {
                println!("PAUSED    for {} more", fmt_minutes(left as f64 / 60.0));
            }
        }
        Cmd::Record => {
            let r = battery::read(&cli.sysfs)?;
            let conn = history::open(&db_path)?;
            history::record(&conn, unix_now(), &r)?;
            println!("recorded {}% {} ({} readings stored)", r.capacity, r.status.as_str(), history::count(&conn)?);
        }
        Cmd::History { days } => {
            let cfg = config::Config::load(&cfg_path)?;
            let conn = history::open(&db_path)?;
            println!("{:<12} {:>5} {:>5} {:>12}", "day", "min%", "max%", "on battery");
            for (day, lo, hi, samples) in history::daily_summary(&conn, unix_now(), days)? {
                let hours = samples * cfg.poll_seconds as f64 / 3600.0;
                println!("{day:<12} {lo:>5} {hi:>5} {:>11.1}h", hours);
            }
        }
        Cmd::Run { dry_run, max_readings } => {
            let cfg = config::Config::load(&cfg_path)?;
            // The history is only for the forecast: without it umeme must still warn, save and suspend.
            let conn = history::open(&db_path).or_else(|e| {
                eprintln!("cannot open {}: {e:#}; guarding without saved history", db_path.display());
                history::open(std::path::Path::new(":memory:"))
            })?;
            let mut guard = guard::Guard::new();
            println!("umeme watching {} every {}s{}", cli.sysfs.display(), cfg.poll_seconds,
                     if dry_run { " (dry run)" } else { "" });
            let mut n = 0u64;
            loop {
                // A failed reading must not kill the guard: report it and try again next time.
                match battery::read(&cli.sysfs) {
                    Ok(r) => {
                        let now = unix_now();
                        let rate = history::record(&conn, now, &r)
                            .and_then(|()| history::drain_rate_per_hour(&conn, now, cfg.learn_hours))
                            .unwrap_or_else(|e| {
                                eprintln!("history not updated: {e:#}");
                                None
                            });
                        let eta = rate.map(|x| history::predict_minutes(r.capacity, x)).or(r.kernel_minutes_left());
                        let mut next = guard.clone();
                        let todo = next.decide(&r, &cfg);
                        if pause::remaining(&pause_file, now).is_some() && !todo.is_empty() {
                            // `guard` stays as it was, so these levels still fire when the pause ends.
                            println!("paused: holding back {todo:?}");
                        } else {
                            guard = next;
                            for action in todo {
                                println!("{}% -> {action:?}", r.capacity);
                                if let Err(e) = actions::execute(action, &cfg, dry_run, eta) {
                                    eprintln!("action {action:?} failed: {e:#}");
                                    if matches!(action, guard::Action::Suspend(_)) {
                                        guard.suspend_failed();
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => eprintln!("reading failed: {e:#}"),
                }
                n += 1;
                if max_readings.is_some_and(|m| n >= m) {
                    break;
                }
                sleep(Duration::from_secs(cfg.poll_seconds));
            }
        }
        Cmd::Pause { duration } => {
            let secs = pause::parse_duration(&duration)?;
            pause::pause_until(&pause_file, unix_now() + secs)?;
            println!("paused for {duration}: umeme records but takes no action until then");
        }
        Cmd::Events { file } => {
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(_) => anyhow::bail!("{} not found: is the module loaded? (sudo insmod umeme_ac.ko)", file.display()),
            };
            let now = unix_now();
            for line in text.lines() {
                // each line: "<unix time> <name> <0|1>"
                let parts: Vec<&str> = line.split_whitespace().collect();
                if let [when, name, online] = parts[..] {
                    let ago = now.saturating_sub(when.parse::<i64>().unwrap_or(now));
                    let what = if online == "1" { "plugged in" } else { "unplugged" };
                    println!("{:>9} ago  {name} {what}", fmt_minutes(ago as f64 / 60.0));
                }
            }
        }
        Cmd::Resume => {
            pause::resume(&pause_file)?;
            println!("resumed");
        }
    }
    Ok(())
}

/// 135.0 -> "2h 15m"
fn fmt_minutes(m: f64) -> String {
    let total = m.round() as i64;
    if total >= 60 { format!("{}h {:02}m", total / 60, total % 60) } else { format!("{total}m") }
}