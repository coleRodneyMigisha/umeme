//! `umeme pause 30m`: switch the actions off for a while. The pause is a file holding the unix
//! time when it ends, so it survives restarts and the running daemon sees it at once.


use anyhow::{Result, bail};
use std::fs;
use std::path::Path;


/// Parse "45s", "30m", "2h", "1d" into seconds.
pub fn parse_duration(text: &str) -> Result<i64> {
    let text = text.trim();
    // The unit is the LAST character; everything before it is the number.
    let Some(unit) = text.chars().last() else { bail!("empty duration") };
    let number = &text[..text.len() - unit.len_utf8()];
    let n: i64 = match number.parse() {
        Ok(n) if n > 0 => n,
        _ => bail!("bad duration {text:?}: use a number then s, m, h or d (e.g. 30m)"),
    };
    let per = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86_400,
        _ => bail!("bad duration {text:?}: the unit must be s, m, h or d"),
    };
    match n.checked_mul(per) {
        Some(secs) if secs <= 366 * 86_400 => Ok(secs),
        _ => bail!("{text:?} is too long: at most 366d"),
    }
}

    /// Pause until unix time `until`.
pub fn pause_until(file: &Path, until: i64) -> Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    // write a second file, then rename: the running daemon never sees a half-written time.
    let part = file.with_extension("part");
    fs::write(&part, until.to_string())?;
    fs::rename(&part, file)?;
    Ok(())
}

/// End the pause now.
pub fn resume(file: &Path) -> Result<()> {
    match fs::remove_file(file) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Seconds of pause left at unix time `now` (None when not paused or the pause is over).
pub fn remaining(file: &Path, now: i64) -> Option<i64> {
    let until: i64 = fs::read_to_string(file).ok()?.trim().parse().ok()?;
    (until > now).then_some(until - now)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("30m").unwrap(), 1800);
        assert_eq!(parse_duration("2h").unwrap(), 7200);
        assert_eq!(parse_duration("1d").unwrap(), 86_400);
        assert!(parse_duration("10").is_err());
        assert!(parse_duration("m").is_err());
        assert!(parse_duration("-5m").is_err());
        assert!(parse_duration("9999999999999999d").is_err());
    }

    #[test]
    fn pause_and_resume() {
        let f = std::env::temp_dir().join(format!("umeme_pause_{}", std::process::id()));
        pause_until(&f, 1000).unwrap();
        assert_eq!(remaining(&f, 400), Some(600));
        assert_eq!(remaining(&f, 1000), None);
        resume(&f).unwrap();
        assert_eq!(remaining(&f, 0), None);
        resume(&f).unwrap(); // resuming twice is fine
    }

}