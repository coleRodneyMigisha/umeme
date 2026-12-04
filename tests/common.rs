// Shared helpers for the day checks (copied into your tests/ folder by check_day.sh).
#![allow(dead_code)]
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

/// A fake /sys/class/power_supply in a temp folder.
pub fn fake_sysfs(tag: &str, capacity: u8, status: &str, ac_online: bool) -> PathBuf {
    let root = std::env::temp_dir().join(format!("umeme_check_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("BAT0")).unwrap();
    fs::create_dir_all(root.join("AC")).unwrap();
    fs::write(root.join("BAT0/type"), "Battery\n").unwrap();
    fs::write(root.join("BAT0/capacity"), format!("{capacity}\n")).unwrap();
    fs::write(root.join("BAT0/status"), format!("{status}\n")).unwrap();
    fs::write(root.join("BAT0/charge_now"), "3000000\n").unwrap();
    fs::write(root.join("BAT0/current_now"), "1500000\n").unwrap();
    fs::write(root.join("AC/type"), "Mains\n").unwrap();
    fs::write(root.join("AC/online"), if ac_online { "1\n" } else { "0\n" }).unwrap();
    root
}

pub fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("umeme_check_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Run the umeme binary with arguments; returns (exit ok?, stdout + stderr).
pub fn umeme(args: &[&str]) -> (bool, String) {
    let out: Output = Command::new(env!("CARGO_BIN_EXE_umeme")).args(args).output().expect("run umeme");
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}
