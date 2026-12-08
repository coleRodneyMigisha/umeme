// Day 3 check: the guard, pause, saving work, the run loop and the service file.
mod common;
use common::*;
use umeme::battery::{Reading, Status};
use umeme::guard::{Action, Guard};
use umeme::{actions, config::Config, pause};

fn bat(capacity: u8, on_ac: bool) -> Reading {
    let status = if on_ac { Status::Charging } else { Status::Discharging };
    Reading { capacity, status, ac_online: on_ac, now: None, rate: None }
}

#[test]
fn day3_guard_levels() {
    let (mut g, c) = (Guard::new(), Config::default());
    assert!(g.decide(&bat(30, false), &c).is_empty());
    assert_eq!(g.decide(&bat(20, false), &c), vec![Action::Warn(20)]);
    assert!(g.decide(&bat(18, false), &c).is_empty());
    assert!(g.decide(&bat(18, true), &c).is_empty());          // charger: re-arm
    assert_eq!(g.decide(&bat(3, false), &c), vec![Action::Warn(3), Action::Save(3), Action::Suspend(3)]);
}

#[test]
fn day3_pause_durations() {
    assert_eq!(pause::parse_duration("45s").unwrap(), 45);
    assert_eq!(pause::parse_duration("30m").unwrap(), 1800);
    assert_eq!(pause::parse_duration("1d").unwrap(), 86_400);
    assert!(pause::parse_duration("30").is_err() && pause::parse_duration("").is_err());
}

#[test]
fn day3_snapshot_repo_keeps_files() {
    let d = temp_dir("d3_repo");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&d).args(a).status().unwrap().success());
    git(&["init", "-q"]);
    std::fs::write(d.join("a.txt"), "one").unwrap();
    git(&["add", "a.txt"]);
    git(&["-c", "user.name=c", "-c", "user.email=c@c", "commit", "-qm", "first"]);
    std::fs::write(d.join("a.txt"), "two (unsaved)").unwrap();
    assert!(actions::snapshot_repo(&d, false).unwrap().is_some());
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "two (unsaved)");
}

#[test]
fn day3_run_dry_run_at_4_percent() {
    let s = fake_sysfs("d3b", 4, "Discharging", false);
    let d = temp_dir("d3b_data");
    std::fs::write(d.join("c.toml"), "poll_seconds = 1\n").unwrap();
    let (ok, out) = umeme(&["--sysfs", s.to_str().unwrap(), "--data-dir", d.to_str().unwrap(),
                            "--config", d.join("c.toml").to_str().unwrap(), "run", "--dry-run", "--max-readings", "1"]);
    assert!(ok, "{out}");
    assert!(out.contains("Warn(4)") && out.contains("Save(4)") && out.contains("Suspend(4)"), "{out}");
    assert!(out.contains("[dry-run]"), "dry run must not really suspend: {out}");
}

#[test]
fn day3_pause_command_silences_actions() {
    let s = fake_sysfs("d3c", 4, "Discharging", false);
    let d = temp_dir("d3c_data");
    let base = ["--sysfs", s.to_str().unwrap(), "--data-dir", d.to_str().unwrap()];
    assert!(umeme(&[&base[..], &["pause", "10m"]].concat()).0);
    let (_, out) = umeme(&[&base[..], &["run", "--dry-run", "--max-readings", "1"]].concat());
    assert!(out.contains("paused") && !out.contains("[dry-run] sh -c"), "{out}");
}

#[test]
fn day3_service_file_exists() {
    let unit = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/systemd/umeme.service"))
        .expect("systemd/umeme.service in your project");
    assert!(unit.contains("ExecStart=") && unit.contains("umeme run") && unit.contains("[Install]"));
}
