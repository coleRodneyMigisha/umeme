// Day 1 check: reading the battery from sysfs, and `umeme status`.
mod common;
use common::*;
use umeme::battery::{self, Status};

#[test]
fn day1_status_text_parses() {
    assert_eq!(Status::parse("Discharging\n"), Status::Discharging);
    assert_eq!(Status::parse("Not charging"), Status::NotCharging);
    assert_eq!(Status::parse("weird"), Status::Unknown);
    assert_eq!(Status::Charging.as_str(), "Charging");
}

#[test]
fn day1_reads_fake_battery() {
    let s = fake_sysfs("d1a", 44, "Discharging", false);
    let r = battery::read(&s).unwrap();
    assert_eq!((r.capacity, r.status, r.ac_online), (44, Status::Discharging, false));
    assert_eq!(r.kernel_minutes_left(), Some(120.0)); // 3000000 / 1500000 h = 2 h
}

#[test]
fn day1_status_command() {
    let s = fake_sysfs("d1b", 44, "Discharging", false);
    let d = temp_dir("d1b_data");
    let (ok, out) = umeme(&["--sysfs", s.to_str().unwrap(), "--data-dir", d.to_str().unwrap(), "status"]);
    assert!(ok, "{out}");
    assert!(out.contains("44%") && out.contains("Discharging") && out.contains("unplugged"), "{out}");
}

#[test]
fn day1_no_battery_is_an_error() {
    let d = temp_dir("d1c_empty");
    assert!(battery::read(&d).is_err());
}
