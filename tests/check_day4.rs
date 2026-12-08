// Day 4 check (optional kernel day): the module source builds, and `umeme events` reads its format.
mod common;
use common::*;

#[test]
fn day4_events_command_reads_the_format() {
    let d = temp_dir("d4");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(d.join("ev"), format!("{} AC 0\n{} AC 1\n", now - 3600, now - 60)).unwrap();
    let (ok, out) = umeme(&["events", "--file", d.join("ev").to_str().unwrap()]);
    assert!(ok, "{out}");
    assert!(out.contains("unplugged") && out.contains("plugged in"), "{out}");
}

#[test]
fn day4_module_builds() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/kernel");
    let ok = std::process::Command::new("make").arg("-C").arg(dir).status().expect("make").success();
    assert!(ok, "make -C kernel failed: read its output above");
    assert!(std::path::Path::new(dir).join("umeme_ac.ko").exists());
}
