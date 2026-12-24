// The guard must still suspend when something around it is broken. Everything here is fake: battery, notify-send, suspend.
mod common;
use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Run `umeme run` at 4% with a fake notify-send, and say how many times it suspended.
fn suspends(tag: &str, notify: &str, suspend: &str, readings: &str, prepare: impl Fn(&Path)) -> usize {
    let sysfs = fake_sysfs(tag, 4, "Discharging", false);
    let d: PathBuf = temp_dir(tag);
    let _ = fs::create_dir_all(d.join("bin"));
    fs::create_dir_all(d.join("data")).unwrap();
    // fake_sysfs and temp_dir share one folder per tag, so put the battery back.
    let sysfs = if sysfs.join("BAT0").exists() { sysfs } else { fake_sysfs(&format!("{tag}_sys"), 4, "Discharging", false) };
    fs::write(d.join("bin/notify-send"), format!("#!/bin/sh\n{notify}\n")).unwrap();
    fs::set_permissions(d.join("bin/notify-send"), fs::Permissions::from_mode(0o755)).unwrap();
    let suspend = suspend.replace("DIR", d.to_str().unwrap());
    fs::write(d.join("c.toml"), format!("poll_seconds = 1\nsuspend_command = {suspend:?}\n")).unwrap();
    prepare(&d.join("data"));
    let path = format!("{}:{}", d.join("bin").display(), std::env::var("PATH").unwrap());
    let out = Command::new(env!("CARGO_BIN_EXE_umeme")).env("PATH", path)
        .arg("--sysfs").arg(&sysfs).arg("--data-dir").arg(d.join("data")).arg("--config").arg(d.join("c.toml"))
        .args(["run", "--max-readings", readings]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    fs::read_to_string(d.join("done")).unwrap_or_default().lines().count()
}

const SUSPEND: &str = "echo S >> DIR/done";

#[test]
fn suspends_when_notifications_fail() {
    assert_eq!(suspends("g_notify", "exit 1", SUSPEND, "1", |_| {}), 1);
}

#[test]
fn suspends_when_the_database_is_damaged() {
    assert_eq!(suspends("g_db", "exit 0", SUSPEND, "1", |data| {
        fs::write(data.join("history.sqlite"), "not a database ".repeat(500)).unwrap();
    }), 1);
}

#[test]
fn levels_passed_during_a_pause_fire_when_it_ends() {
    assert_eq!(suspends("g_pause", "exit 0", SUSPEND, "5", |data| {
        umeme::pause::pause_until(&data.join("paused_until"), umeme::unix_now() + 2).unwrap();
    }), 1);
}

#[test]
fn a_refused_suspend_is_tried_again() {
    let once = "[ -f DIR/tried ] && echo S >> DIR/done || { touch DIR/tried; exit 1; }";
    assert_eq!(suspends("g_retry", "exit 0", once, "4", |_| {}), 1);
}
