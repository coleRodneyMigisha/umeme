//! The `umeme` command line. Every subcommand is a thin layer over the library in src/lib.rs


use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use umeme::battery;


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
    Status
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let _not_used_until_day_2 = (&cli.config, &cli.data_dir);

    match cli.command {
        Cmd::Status => {
            let r = battery::read(&cli.sysfs)?;
            println!("battery {}% {}", r.capacity, r.status.as_str());
            println!("charger {}", if r.ac_online { "plugged in" } else { "unplugged" });
            if let Some(m) = r.kernel_minutes_left() {
                println!("kernel    {} left (from current_now / power_now)", fmt_minutes(m));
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
