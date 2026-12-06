// Day 2 check: config, the history database, learning the drain rate.
mod common;
use common::*;
use std::path::Path;
use umeme::battery::{Reading, Status};
use umeme::{config::Config, history};

#[test]
fn day2_config_defaults_and_partial_file() {
    let d = temp_dir("d2a");
    assert_eq!(Config::load(&d.join("missing.toml")).unwrap(), Config::default());
    std::fs::write(d.join("c.toml"), "warn_percent = 25\n").unwrap();
    let c = Config::load(&d.join("c.toml")).unwrap();
    assert_eq!((c.warn_percent, c.save_percent, c.suspend_percent), (25, 10, 5));
    std::fs::write(d.join("bad.toml"), "save_percent = 50\n").unwrap();
    assert!(Config::load(&d.join("bad.toml")).is_err(), "save above warn must be refused");
}

#[test]
fn day2_learns_drain_rate() {
    let conn = history::open(Path::new(":memory:")).unwrap();
    for i in 0..=30i64 {
        let r = Reading { capacity: (90 - i / 3) as u8, status: Status::Discharging, ac_online: false, now: None, rate: None };
        history::record(&conn, i * 60, &r).unwrap(); // -1% every 3 min = 20%/h
    }
    let rate = history::drain_rate_per_hour(&conn, 1800, 72).unwrap().expect("enough data");
    assert!((rate - 20.0).abs() < 0.01, "rate {rate}");
    assert!((history::predict_minutes(40, rate) - 120.0).abs() < 0.5);
    assert_eq!(history::count(&conn).unwrap(), 31);
}

#[test]
fn day2_record_and_history_commands() {
    let s = fake_sysfs("d2b", 61, "Charging", true);
    let d = temp_dir("d2b_data");
    let base = ["--sysfs", s.to_str().unwrap(), "--data-dir", d.to_str().unwrap()];
    let (ok, out) = umeme(&[&base[..], &["record"]].concat());
    assert!(ok && out.contains("61%"), "{out}");
    assert!(d.join("history.sqlite").exists());
    let (ok, out) = umeme(&[&base[..], &["history"]].concat());
    assert!(ok && out.contains("61"), "{out}");
    let (ok, out) = umeme(&["init-config"]);
    assert!(ok && out.contains("warn_percent = 20"), "{out}");
}
