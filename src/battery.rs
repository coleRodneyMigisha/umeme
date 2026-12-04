//! Reading the battery and the charger from sysfs (/sys/class/power_supply).
//!
//! Every power supply the kernel knows about is a folder there (BAT0, AC, ...). Each file in the folder holds ONE value as text, e.g. `capacity` golds "44\n". We never write to these files.

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};

/// The default place where linux lists power supplies.
pub const DEFAULT_SYSFS: &str = "/sys/class/power_supply";

// What the battery is doing right now (the kernel's `status` file).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Charging,
    Discharging,
    Full,
    NotCharging,
    Unknown
}

impl Status {
    // Turn the test from the `status` file into a Status. Unknown text becomes Unknown.
    pub fn parse(text: &str) -> Status {
        match text.trim() {
            "Charging" => Status::Charging,
            "Discharging" => Status::Discharging,
            "Full" => Status::Full,
            "Not charging" => Status::NotCharging,
            _ => Status::Unknown
        }
    }

    // The text we store in the database and print (the reverse of parse)
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Charging => "Charging",
            Status::Discharging => "Discharging",
            Status::Full => "Full",
            Status::NotCharging => "Not charging",
            Status::Unknown => "Unknown"
        }
    }
}


// One snapshot of the power situation.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    // Battery level, 0-100 (the `capacity` file).
    pub capacity: u8,
    // Charging, Discharging, ...
    pub status: Status,
    // Is the charger plugged in? (`online` of the Mains supply; false if there is none)
    pub ac_online: bool,
    // Charge or energy left now (µAh from charge_now, or µWh from energy_now), if reported.
    pub now: Option<f64>,
    // The present drain or charge rate (µA from current_now, or µW from power_now), if reported.
    pub rate: Option<f64>
}

impl Reading {
    // The kernel's own idea of minutes left: amount left / rate. Only meaningful while discharging and when the rate is above zero.
    pub fn kernel_minutes_left(&self) -> Option<f64> {
        match (self.status, self.now, self.rate) {
            (Status::Discharging, Some(now), Some(rate)) if rate > 0.0 => Some(now / rate * 60.0),
            _ => None
        }
    }
}


// Read a sysfs file and trim the trailing newline
fn read_text(path: &Path) -> Result<String> {
    let text = fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok(text.trim().to_string())
}

// Read a sysfs file that holds a number. A missing file gives None (not every laptop has avery file).
fn read_number(path: &Path) -> Option<f64> {
    read_text(path).ok()?.parse::<f64>().ok()
}

// Find the first supply whose `type` file says `wanted` ("Battery" or "Mains").
pub fn find_supply(sysfs: &Path, wanted: &str) -> Result<Option<PathBuf>> {
    let mut found: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(sysfs).with_context(|| format!("cannot list {}", sysfs.display()))? {
        let dir = entry?.path();
        if read_text(&dir.join("type")).map(|t| t == wanted).unwrap_or(false) {
            found.push(dir)
        }
    }
    found.sort(); // BAT0 before BAT1: same answer every timw
    Ok(found.into_iter().next())
}


// Take one Reading from the sysfs folder `sysfs`.
pub fn read(sysfs: &Path) -> Result<Reading> {
    let Some(bat) = find_supply(sysfs, "Battery")? else {
        bail!("no battery found in {}", sysfs.display());
    };
    let capacity: u8 = read_text(&bat.join("capacity"))?
        .parse()
        .context("Capacity is not a number")?;
    let status = Status::parse(&read_text(&bat.join("status")).unwrap_or_default());
    let ac_online = match find_supply(sysfs, "Mains")? {
        Some(ac) => read_text(&ac.join("online")).map(|v| v == "1").unwrap_or(false),
        None => false
    };
    let now = read_number(&bat.join("charge_now")).or_else(|| read_number(&bat.join("energy_now")));
    let rate = read_number(&bat.join("current_now")).or_else(|| read_number(&bat.join("power_now")));
    Ok(Reading { capacity: capacity.min(100), status, ac_online, now, rate })
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::FakeSysfs;

    #[test]
    fn reads_a_discharging_battery() {
        let fake = FakeSysfs::new("bat_dis");
        fake.battery("BAT0", 44, "Discharging", Some((2_000_000, 1_000_000)));
        fake.ac("AC", false);
        let r = read(fake.path()).unwrap();
        assert_eq!(r.capacity, 44);
        assert_eq!(r.status, Status::Discharging);
        assert!(!r.ac_online);
        assert_eq!(r.kernel_minutes_left(), Some(120.0));
    }

    #[test]
    fn no_estimate_while_charging() {
        let fake = FakeSysfs::new("bat_chg");
        fake.battery("BAT0", 80, "Charging", Some((2_000_000, 1_000_000)));
        fake.ac("AC", true);
        let r = read(fake.path()).unwrap();
        assert!(r.ac_online);
        assert_eq!(r.kernel_minutes_left(), None);
    }

    #[test]
    fn missing_battery_is_a_clear_error() {
        let fake = FakeSysfs::new("no_bat");
        fake.ac("AC", true);
        let err = read(fake.path()).unwrap_err().to_string();
        assert!(err.contains("no battery"), "{err}");
    }
}
