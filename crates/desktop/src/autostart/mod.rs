//! Start at login, per user and without admin rights (plan task 10): a macOS LaunchAgent that
//! starts `<exe> --autostart` at login and again when Pray1st dies (not after "Quit"). The
//! `--autostart` instance waits on the single-instance lock, so it takes over at once when the
//! main instance dies. Turned on only by the Setup button (user decision 3).
use std::path::{Path, PathBuf};

use pray1st_core::{LockPhase, SettingsError};

pub const LABEL: &str = "id.pray1st.desktop";
/// Written by "Quit" so the waiting `--autostart` instance exits instead of taking over.
const QUIT_MARKER: &str = "quit";

/// `~/Library/LaunchAgents/id.pray1st.desktop.plist`.
pub fn agent_path(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"))
}

/// The LaunchAgent: run at login, restarted after a crash or kill but not after a clean exit,
/// GUI sessions only. `data_dir`: the `PRAY1ST_DATA_DIR` this instance runs with (QA), so the
/// started instance uses the same data.
pub fn launch_agent_plist(exe: &Path, home: &Path, data_dir: Option<&Path>) -> String {
    use plist::{Dictionary, Value};
    let s = |v: &str| Value::String(v.into());
    let mut d = Dictionary::new();
    d.insert("Label".into(), s(LABEL));
    d.insert(
        "ProgramArguments".into(),
        Value::Array(vec![s(&exe.to_string_lossy()), s("--autostart")]),
    );
    d.insert("RunAtLoad".into(), Value::Boolean(true));
    let mut keep = Dictionary::new();
    keep.insert("SuccessfulExit".into(), Value::Boolean(false));
    d.insert("KeepAlive".into(), Value::Dictionary(keep));
    d.insert("LimitLoadToSessionType".into(), s("Aqua"));
    d.insert("ProcessType".into(), s("Interactive"));
    d.insert(
        "StandardErrorPath".into(),
        s(&home
            .join("Library/Logs/Pray1st/launchd.log")
            .to_string_lossy()),
    );
    if let Some(dir) = data_dir {
        let mut env = Dictionary::new();
        env.insert("PRAY1ST_DATA_DIR".into(), s(&dir.to_string_lossy()));
        d.insert("EnvironmentVariables".into(), Value::Dictionary(env));
    }
    let mut out = Vec::new();
    match Value::Dictionary(d).to_writer_xml(&mut out) {
        Ok(()) => String::from_utf8_lossy(&out).into_owned(),
        Err(e) => {
            log::error!("autostart: plist not written: {e}");
            String::new()
        }
    }
}

/// Only an installed app bundle (`…/Pray1st.app/Contents/MacOS/…`) outside a cargo `target/`
/// folder may start at login; a build folder moves and is deleted.
pub fn is_installed_exe(exe: &Path) -> bool {
    let parts: Vec<String> = exe
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let in_bundle = parts
        .windows(3)
        .any(|w| w[0].ends_with(".app") && w[1] == "Contents" && w[2] == "MacOS");
    in_bundle && !parts.iter().any(|p| p == "target")
}

/// Turning start at login off is a way out of the lock: refused while locked (like settings).
pub fn may_disable(phase: &LockPhase) -> Result<(), SettingsError> {
    match phase {
        LockPhase::Locked { .. } => Err(SettingsError::Locked),
        LockPhase::Free => Ok(()),
    }
}

/// "Quit": the waiting `--autostart` instance must not take over.
pub fn mark_quit(data: &Path) {
    if let Err(e) = std::fs::write(data.join(QUIT_MARKER), "") {
        log::warn!("autostart: quit marker not written: {e}");
    }
}

/// `true` (and the marker is gone) when the last main instance was quit by the user.
pub fn take_quit_marker(data: &Path) -> bool {
    std::fs::remove_file(data.join(QUIT_MARKER)).is_ok()
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{disable, enable, enabled};

/// shortcut: Windows Task Scheduler / Linux systemd come with plan tasks 12 and 13.
#[cfg(not(target_os = "macos"))]
pub fn enable(_exe: &Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}
#[cfg(not(target_os = "macos"))]
pub fn disable() -> std::io::Result<()> {
    Ok(())
}
#[cfg(not(target_os = "macos"))]
pub fn enabled() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_core::testutil::wib;
    use pray1st_ui::testsupport::{linked_engine, temp_dir};

    #[test]
    fn launch_agent_keeps_alive_on_failure() {
        let p = launch_agent_plist(
            Path::new("/Applications/Pray1st.app/Contents/MacOS/pray1st-desktop"),
            Path::new("/Users/u"),
            None,
        );
        let v = plist::Value::from_reader_xml(p.as_bytes()).unwrap();
        let d = v.as_dictionary().unwrap();
        assert_eq!(d["Label"].as_string(), Some("id.pray1st.desktop"));
        assert_eq!(
            d["KeepAlive"].as_dictionary().unwrap()["SuccessfulExit"].as_boolean(),
            Some(false)
        );
        assert_eq!(d["RunAtLoad"].as_boolean(), Some(true));
        assert_eq!(
            d["ProgramArguments"].as_array().unwrap()[1].as_string(),
            Some("--autostart")
        );
        assert_eq!(
            d["StandardErrorPath"].as_string(),
            Some("/Users/u/Library/Logs/Pray1st/launchd.log")
        );
        assert!(d.get("EnvironmentVariables").is_none());
        let qa = launch_agent_plist(
            Path::new("/x"),
            Path::new("/Users/u"),
            Some(Path::new("/q")),
        );
        let v = plist::Value::from_reader_xml(qa.as_bytes()).unwrap();
        assert_eq!(
            v.as_dictionary().unwrap()["EnvironmentVariables"]
                .as_dictionary()
                .unwrap()["PRAY1ST_DATA_DIR"]
                .as_string(),
            Some("/q")
        );
    }

    #[test]
    fn only_installed_bundle_autostarts() {
        assert!(is_installed_exe(Path::new(
            "/Applications/Pray1st.app/Contents/MacOS/pray1st-desktop"
        )));
        assert!(is_installed_exe(Path::new(
            "/Users/u/Applications/Pray1st.app/Contents/MacOS/pray1st-desktop"
        )));
        assert!(!is_installed_exe(Path::new(
            "/Users/u/src/target/debug/pray1st-desktop"
        )));
        assert!(!is_installed_exe(Path::new(
            "/Users/u/src/target/desktop/Pray1st.app/Contents/MacOS/pray1st-desktop"
        )));
    }

    #[test]
    fn turning_off_is_refused_while_locked() {
        let mut e = linked_engine();
        assert!(may_disable(&e.snapshot(wib(1, 9, 0)).unwrap().phase).is_ok());
        assert!(matches!(
            may_disable(&e.snapshot(wib(1, 11, 40)).unwrap().phase),
            Err(SettingsError::Locked)
        ));
    }

    #[test]
    fn quit_marker_is_taken_once() {
        let d = temp_dir("quit-marker");
        assert!(!take_quit_marker(&d));
        mark_quit(&d);
        assert!(take_quit_marker(&d));
        assert!(!take_quit_marker(&d));
    }
}
