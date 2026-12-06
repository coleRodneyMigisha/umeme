//! The `umeme` command line. Every subcommand is a thin layer over the library in src/lib.rs


use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use umeme::{battery, config, history, unix_now};


#[derive(Parser)]
#[command(name = "umeme", version, about = "Battery and power-cut guard")]
struct Cli {
    // Where to read power supplies from (tests point this at a fake folder)
    #[arg(long, global = true, default_value = battery::DEFAULT_SYSFS)]
    sysfs: PathBuf,
    // Config file (default: ~/.config/umeme/config.toml).
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    // Folder for the database and pause file (default: ~/.local/share/umeme).
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd
}


#[derive(Subcommand)]
enum Cmd {
    // Show the batter now, the learnt drain rate and the time left.
    Status,
    // take one reading and store it in the history database.
    Record,
    // show a summary per day.
    History {
        #[arg(long, default_value_t = 7)]
        days: u64
    },
    // print the default config file (save it with `umeme init-config > ~/.config/umeme/config.toml`).
    InitConfig
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg_path = cli.config.clone().unwrap_or_else(config::default_config_path);
    let data_dir = cli.data_dir.clone().unwrap_or_else(config::default_data_dir);
    let db_path = data_dir.join("history.sqlite");

    match cli.command {
        Cmd::InitConfig => print!("{}", config::Config::default_toml()),
        Cmd::Status => {
            let cfg = config::Config::load(&cfg_path)?;
            let r = battery::read(&cli.sysfs)?;
            println!("battery {}% {}", r.capacity, r.status.as_str());
            println!("charger {}", if r.ac_online { "plugged in" } else { "unplugged" });
            if let Some(m) = r.kernel_minutes_left() {
                println!("kernel {} left (from current_now / power_now", fmt_minutes(m));
            }
            let conn = history::open(&db_path)?;
            match history::drain_rate_per_hour(&conn, unix_now(), cfg.learn_hours)? {
                Some(rate) => {
                    println!("learnt    {rate:.1}% per hour on battery");
                    println!("predict   {} left at that rate", fmt_minutes(history::predict_minutes(r.capacity, rate)));
                }
                None => println!("learnt    not enough history yet (run the service for a while on battery)")
            }
            println!("levels    warn {}% / save {}% / suspend {}%", cfg.warn_percent, cfg.save_percent, cfg.suspend_percent);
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
    }
    Ok(())
}


// 135.0 -> "2h 15m"
fn fmt_minutes(m: f64) -> String {
    let total = m.round() as i64;
    if total >= 60 { format!("{}h {:02}m", total / 60, total % 60)} else { format!("{total}m")}
}
