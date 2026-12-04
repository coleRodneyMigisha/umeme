//! Test helper: a fake /sys/class/power_supply in a temporary folder, so tests never depend on the real laptop's battery.


use std::fs;
use std::path::{Path, PathBuf};


pub struct FakeSysfs {
    root: PathBuf
}

impl FakeSysfs {
    // Make an empty fake sysfs folder, `name` keeps parallel tests apart.

    pub fn new(name: &str) -> FakeSysfs {
        let root = std::env::temp_dir().join(format!("umeme_test_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        FakeSysfs { root }
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    // Add a battery. `charge` is Some((charge_now µAh, current_now µA))
    pub fn battery(&self, name: &str, capacity: u8, status: &str, charge: Option<(u64, u64)>) {
        let dir = self.root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("type"), "Battery\n").unwrap();
        fs::write(dir.join("capacity"), format!("{capacity}\n")).unwrap();
        fs::write(dir.join("status"), format!("{status}\n")).unwrap();
        if let Some((now, rate)) = charge {
            fs::write(dir.join("charge_now"), format!("{now}\n")).unwrap();
            fs::write(dir.join("current_now"), format!("{rate}\n")).unwrap();
        }
    }

    // Add a charger (a "Mains" supply).
    pub fn ac(&self, name: &str, online: bool) {
        let dir = self.root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("type"), "Mains\n").unwrap();
        fs::write(dir.join("online"), if online { "1\n" } else { "0\n" }).unwrap();
    }
}

impl Drop for FakeSysfs {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
