//! doing things: notifications, saving work, suspending. 
//! everything here runs other programs (notify-send, git, sh, systemctl), so in --dry-run mode, we only print what we would run.


use crate::config::Config;
use crate::guard::Action;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// how long to wait for a program before moving on. it is left running, never killed: a slow save may still finish.
/// (without a limit, one stuck program would keep umeme from ever suspending the laptop.)
const WAIT: Duration = Duration::from_secs(60);
const NOTIFY_WAIT: Duration = Duration::from_secs(5);

/// wait for `child` up to `limit`. None: it is still running.
fn wait(child: Child, limit: Duration) -> Result<Option<Output>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || tx.send(child.wait_with_output()));
    match rx.recv_timeout(limit) {
        Ok(out) => Ok(Some(out?)),
        Err(_) => Ok(None),
    }
}


/// run one action.
/// errors in one save hook do not stop the others; they are reported at the end.
pub fn execute(action: Action, cfg: &Config, dry_run: bool, minutes_left:Option<f64>) -> Result<()> {
    let eta = minutes_left.map(|m| format!(", about {:.0} min left", m)).unwrap_or_default();
    match action {
        Action::Warn(pct) => notify("normal", &format!("Battery at {pct}%{eta}"), "Plug in the charger soon.", dry_run),
        Action::Save(pct) => {
            tell(&format!("Battery at {pct}%: saving your work"), "Snapshotting repositories.", dry_run);
            save_all(cfg, dry_run)
        }
        Action::Suspend(pct) => {
            tell(&format!("Battery at {pct}%: suspending now"), "Plug in, then wake the laptop.", dry_run);
            run_shell(&cfg.suspend_command, dry_run)
        }
    }
}


/// a critical notification that may fail: saving and suspending must go on without it.
fn tell(title: &str, body: &str, dry_run: bool) {
    if let Err(e) = notify("critical", title, body, dry_run) {
        eprintln!("notification failed: {e:#}");
    }
}


/// show a desktop notification with notify-send. 
/// `urgency` is "low", "normal", or "critical".
pub fn notify(urgency: &str, title: &str, body: &str, dry_run: bool) -> Result<()> {
    if dry_run {
        println!("[dry_run] notify ({urgency}): {title} - {body}");
        return Ok(());
    }
    let child = Command::new("notify-send").args(["--app-name=umeme", "-u", urgency, title, body]).spawn().context("could not start notify-send")?;
    match wait(child, NOTIFY_WAIT)? {
        Some(out) if !out.status.success() => bail!("notify-send failed: {}", out.status),
        Some(_) => Ok(()),
        None => bail!("notify-send did not answer within {} s", NOTIFY_WAIT.as_secs()),
    }
}


/// snapshot every repo, then run every save command.
/// keep going after a failure.
pub fn save_all(cfg: &Config, dry_run: bool) -> Result<()> {
    let mut failures = Vec::new();
    for repo in &cfg.repos {
        match snapshot_repo(repo, dry_run) {
            Ok(Some(sha)) => println!("saved {} as stash {}", repo.display(), &sha[..12.min(sha.len())]),
            Ok(None) => println!("{}: nothing to save", repo.display()),
            Err(e) => failures.push(format!("{}: {e:#}", repo.display()))
        }
    }
    for cmd in &cfg.save_commands {
        if let Err(e) = run_shell(cmd, dry_run) {
            failures.push(format!("{cmd}: {e:#}"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        bail!("some saves failed:\n {}", failures.join("\n "))
    }
}


/// save a repo's uncommitted changes without your files:
/// `git stash create` makes a stash commit of the work tree and index but changes nothing;
/// `git stash store` then records it in the stash list, so `git stash list` shows it.
/// returns Ok(None) when there is nothing to save. (untracked files are not included.)
pub fn snapshot_repo(repo: &Path, dry_run: bool) -> Result<Option<String>> {
    if dry_run {
        println!("[dry-run git -C {} stash create && git stash store", repo.display());
        return Ok(None);
    }
    let child = Command::new("git").arg("-C").arg(repo).args(["stash", "create", "umeme autosave"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("could not start git")?;
    let Some(out) = wait(child, WAIT)? else {
        bail!("git stash create did not finish within {} s", WAIT.as_secs());
    };
    if !out.status.success() {
        bail!("git stash create failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if sha.is_empty() {
        return Ok(None); // clean work tree
    }
    let stored = Command::new("git").arg("-C").arg(repo).args(["stash", "store", "-m", "umeme autosave (low battery)", &sha]).status()?;
    if !stored.success() {
        bail!("git stash store failed");
    }
    Ok(Some(sha))
}


/// Run a command line with `sh -c`.
pub fn run_shell(cmd: &str, dry_run: bool) -> Result<()> {
    if dry_run {
        println!("[dry-run] sh -c {cmd:?}");
        return Ok(());
    }
    let child = Command::new("sh").arg("-c").arg(cmd).spawn().with_context(|| format!("could not run {cmd:?}"))?;
    match wait(child, WAIT)? {
        Some(out) if !out.status.success() => bail!("{cmd:?} exited with {}", out.status),
        Some(_) => {}
        None => eprintln!("{cmd:?} is still running after {} s: moving on", WAIT.as_secs()),
    }
    Ok(())
}
    
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").arg("-C").arg(dir).args(args).status().unwrap().success();
        assert!(ok, "git {args:?} failed");
    }
    
    #[test]
    fn snapshot_saves_changes_and_leaves_files_alone() {
        let dir = std::env::temp_dir().join(format!("umeme_git_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"]);
        git(&dir, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty",
        "-m", "start"]);
        fs::write(dir.join("notes.txt"), "v1").unwrap();
        git(&dir, &["add", "notes.txt"]);
        git(&dir, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "add
        notes"]);
        
        assert_eq!(snapshot_repo(&dir, false).unwrap(), None); // clean: nothing to save
        fs::write(dir.join("notes.txt"), "v2 unsaved work").unwrap();
        let sha = snapshot_repo(&dir, false).unwrap().expect("a stash commit");
        assert_eq!(fs::read_to_string(dir.join("notes.txt")).unwrap(), "v2 unsaved work"); // untouched
        let list = Command::new("git").arg("-C").arg(&dir).args(["stash",
        "list"]).output().unwrap();
        assert!(String::from_utf8_lossy(&list.stdout).contains("umeme autosave"));
        assert_eq!(sha.len(), 40);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn save_all_preserves_repository_error_details() {
        let missing = std::env::temp_dir().join(format!("umeme_missing_repo_{}", std::process::id()));
        let cfg = Config { repos: vec![missing], ..Config::default() };
        let err = save_all(&cfg, false).unwrap_err().to_string();
        assert!(err.contains("git stash create failed"), "{err}");
    }

    #[test]
    fn shell_failure_is_reported() {
        assert!(run_shell("exit 3", false).is_err());
        assert!(run_shell("true", false).is_ok())
    }
}