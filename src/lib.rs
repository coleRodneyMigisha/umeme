//! umeme: a battery and power-cut guard.
//! The library holds all the logic; src/main.rs is only the command line on top of it.

pub mod battery;
pub mod config;
pub mod guard;
pub mod actions;
pub mod pause;
pub mod history;

#[cfg(not(target_os = "linux"))]
compile_error!("umeme only supports Linux: it reads the battery from /sys/class/power_supply and uses systemd.");

#[cfg(test)]
mod testutil;


// the current unix time in seconds
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("clock is after 1970").as_secs() as i64
}
