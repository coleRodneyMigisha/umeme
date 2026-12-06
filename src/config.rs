//! Settings, read from a TOML file. Every setting has a default, so the file is optional and may contain only the settings you want to change.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)] // a missing setting takes its value from Config::default()
pub struct Config {
    // seconds between two readings.
    pub poll_seconds: u64,
    // at or below this %, while discharging: a warning notification.
    pub warn_percent: u8,
    // at or below this %: run the save hooks.
    pub save_percent: u8,
    // at or below this %: suspend the laptop.
    pub suspend_percent: u8,
    // git repositories to snapshot when saving (with `git stash create` + `git stash store`).
    pub repos: Vec<PathBuf>,
    // extra shell commands to run when saving, e.g. "pkill -USR1 myeditor".
    pub save_commands: Vec<String>,
    // the command that suspends the laptop.
    pub suspend_command: String,
    // how many hours of history to learn the drain rate from.
    pub learn_hours: u64
}

impl Default for Config {
    fn default() -> Config {
        Config {
            poll_seconds: 30,
            warn_percent: 20,
            save_percent: 10,
            suspend_percent: 5,
            repos: Vec::new(),
            save_commands: Vec::new(),
            suspend_command: "systemctl suspend".to_string(),
            learn_hours: 72
        }
    }
}

impl Config {
    // Read the config file. If it does not exist, use the defaults (not an error).
    pub fn load(path: &Path) -> Result<Config> {
        if !path.exists() {
            return Ok(Config::default());
        }
        let text = fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        let cfg: Config = toml::from_str(&text).with_context(|| format!("bad TOML in {}", path.display()))?;
        cfg.check()?;
        Ok(cfg)
    }

    // Thresholds must go down: warn > save > suspend, all at most 100.
    pub fn check(&self) -> Result<()> {
        if !(self.warn_percent <= 100
            && self.warn_percent > self.save_percent
            && self.save_percent > self.suspend_percent)
        {
            anyhow::bail!(
                "thresholds must satify 100 >= warn > save > suspend (got {} / {} / {})",
                self.warn_percent, self.save_percent, self.suspend_percent
            );
        }
        if self.poll_seconds == 0 {
            anyhow::bail!("poll_seconds must be at least 1");
        }
        Ok(())
    }

    // the default, settings as TOML text (for `umeme init-config`).
    pub fn default_toml() -> String {
        toml::to_string_pretty(&Config::default()).expect("details always serialize")
    }
}


// ~/.config/umeme/config.toml (or $XDG_CONFIG_HOME/umeme/config.toml).
pub fn default_config_path() -> PathBuf {
    xdg_dir("XDG_CONFIG_HOME", ".config").join("umeme").join("config.toml")
}

// ~/.local/share/umeme (or $XDG_DATA_HOME/umeme): the database and the pause file live here.
pub fn default_data_dir() -> PathBuf {
    xdg_dir("XDG_DATA_HOME", ".local/share").join("umeme")
}

fn xdg_dir(var: &str, fallback: &str) -> PathBuf {
    match std::env::var_os(var) {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_keeps_other_defaults() {
        let cfg: Config = toml::from_str("warn_percent = 30\nrepos = [\"/tmp/x\"]").unwrap();
        assert_eq!(cfg.warn_percent, 30);
        assert_eq!(cfg.save_percent, 10);
        assert_eq!(cfg.repos, vec![PathBuf::from("/tmp/x")]);
    }

    #[test]
    fn thresholds_must_go_down() {
        let cfg = Config { save_percent: 25, ..Config::default() };
        assert!(cfg.check().is_err());
        assert!(Config::default().check().is_ok());
    }

    #[test]
    fn default_toml_round_trips() {
        let back: Config = toml::from_str(&Config::default_toml()).unwrap();
        assert_eq!(back, Config::default());
    }
}
