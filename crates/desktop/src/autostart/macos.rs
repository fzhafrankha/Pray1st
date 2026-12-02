//! The LaunchAgent file and `launchctl` (per user, no admin rights).
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;

use super::{LABEL, agent_path, launch_agent_plist};

fn home() -> io::Result<std::path::PathBuf> {
    dirs::home_dir().ok_or_else(|| io::Error::other("no home folder"))
}

/// `gui/<uid>`: the logged-in user's launchd domain (the home folder's owner).
fn domain(home: &Path) -> io::Result<String> {
    Ok(format!("gui/{}", std::fs::metadata(home)?.uid()))
}

fn launchctl(args: &[&str]) -> io::Result<bool> {
    let out = Command::new("/bin/launchctl").args(args).output()?;
    if !out.status.success() {
        log::info!(
            "autostart: launchctl {} -> {}: {}",
            args.join(" "),
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out.status.success())
}

/// This process is the LaunchAgent's job: `bootout` would terminate it.
fn is_job() -> bool {
    std::env::var("XPC_SERVICE_NAME").is_ok_and(|n| n == LABEL)
}

/// Writes the agent and loads it (it starts a waiting `--autostart` instance at once).
pub fn enable(exe: &Path) -> io::Result<()> {
    let home = home()?;
    let path = agent_path(&home);
    let data = std::env::var_os("PRAY1ST_DATA_DIR").map(std::path::PathBuf::from);
    let text = launch_agent_plist(exe, &home, data.as_deref());
    if text.is_empty() {
        return Err(io::Error::other("plist not written"));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::create_dir_all(home.join("Library/Logs/Pray1st"))?;
    std::fs::write(&path, text)?;
    let domain = domain(&home)?;
    let service = format!("{domain}/{LABEL}");
    // Undo an earlier `disable` (see below).
    let _ = launchctl(&["enable", &service]);
    if is_job() {
        // Loaded already (this very process): the file is enough for the next login.
        return Ok(());
    }
    // Already loaded (an older exe path): replace it.
    let _ = launchctl(&["bootout", &service]);
    if launchctl(&["bootstrap", &domain, &path.to_string_lossy()])? {
        Ok(())
    } else {
        Err(io::Error::other("launchctl bootstrap failed"))
    }
}

/// Unloads the agent (its waiting instance exits) and deletes the file. When this process is
/// the job itself it is only disabled, so turning the option off does not end Pray1st.
pub fn disable() -> io::Result<()> {
    let home = home()?;
    let service = format!("{}/{LABEL}", domain(&home)?);
    let _ = launchctl(&[if is_job() { "disable" } else { "bootout" }, &service]);
    match std::fs::remove_file(agent_path(&home)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub fn enabled() -> bool {
    home().is_ok_and(|h| agent_path(&h).is_file())
}
