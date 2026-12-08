//! umeme: a battery and power-cut guard.
//! The library holds all the logic; src/main.rs is only the command line on top of it.

pub mod battery;
pub mod config;
pub mod guard;
pub mod actions;
pub mod pause;
pub mod history;


#[cfg(test)]
mod testutil;


// the current unix time in seconds
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("clock is after 1970").as_secs() as i64
}
