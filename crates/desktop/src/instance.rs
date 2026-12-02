//! Single instance: the first process holds `pray1st.lock`; later launches forward a command
//! through the `inbox` file and exit, except `--autostart`, which waits to take over.
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use pray1st_core::Language;

use crate::dview::GuardStatus;

const LOCK: &str = "pray1st.lock";
const INBOX: &str = "inbox";

#[derive(Debug, PartialEq)]
pub enum SecondAction {
    /// Block on the lock until the main instance dies, then become it.
    Wait,
    /// Append this line to the inbox and exit.
    Forward(String),
}

pub fn second_instance_action(args: &[String]) -> SecondAction {
    if args.iter().any(|a| a == "--autostart") {
        return SecondAction::Wait;
    }
    match args.iter().position(|a| a == "--cmd") {
        Some(i) => SecondAction::Forward(args.get(i + 1).cloned().unwrap_or_default()),
        None => SecondAction::Forward("show".into()),
    }
}

/// `Ok(file)` when this process is the main instance (keep the file open for its lifetime);
/// `Err(file)` when another process holds the lock.
pub fn try_lock(dir: &Path) -> io::Result<Result<File, File>> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK))?;
    match f.try_lock() {
        Ok(()) => Ok(Ok(f)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(Err(f)),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

pub fn push_inbox(dir: &Path, line: &str) -> io::Result<()> {
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(INBOX))?;
    writeln!(f, "{}", line.trim())
}

/// Lines queued since the last call (oldest first); the inbox is emptied.
// shortcut: a line written between the rename and the read is lost once; fine for human
// commands, switch to a local socket if sync (plan 4) uses it.
pub fn take_inbox(dir: &Path) -> Vec<String> {
    let reading = dir.join("inbox.reading");
    if std::fs::rename(dir.join(INBOX), &reading).is_err() {
        return Vec::new();
    }
    let text = std::fs::read_to_string(&reading).unwrap_or_default();
    let _ = std::fs::remove_file(&reading);
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Show,
    /// Debug builds only: set the location.
    Loc(f64, f64),
    /// Debug builds only: a `pray1st_ui::clock::debug_target` command.
    Jump(String),
    /// Debug builds only: pretend the enforcement backend reports this status.
    Guard(GuardStatus),
    /// Debug builds only: the language choice (`id`, `en`, `system`).
    Lang(Language),
    /// Debug builds only: force the light or dark theme (`light`, `dark`, `system`) for
    /// comparing screens with the Figma frames.
    Scheme(String),
    /// Debug builds only: mark one app id as allowed while locked (QA data sets lock only
    /// the test apps it chose).
    Allow(String),
    /// Debug builds only: open a screen by name (`home`, `history`, `settings`, `rules`,
    /// `uzur`, `welcome`, `setup`, `location`) for screenshots without clicking.
    Screen(String),
    /// Debug builds only: the tray's "Quit" (refused during a lock), for the start-at-login
    /// QA without clicking the menu bar.
    Quit,
}

pub fn parse_command(line: &str) -> Option<Command> {
    let line = line.trim();
    let (verb, arg) = line.split_once(' ').unwrap_or((line, ""));
    match verb {
        "show" if arg.is_empty() => Some(Command::Show),
        "loc" if cfg!(debug_assertions) => {
            let (lat, lon) = arg.split_once(',')?;
            let lat = lat.trim().parse::<f64>().ok()?;
            let lon = lon.trim().parse::<f64>().ok()?;
            ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon))
                .then_some(Command::Loc(lat, lon))
        }
        "jump" if cfg!(debug_assertions) && !arg.trim().is_empty() => {
            Some(Command::Jump(arg.trim().into()))
        }
        "guard" if cfg!(debug_assertions) => Some(Command::Guard(match arg.trim() {
            "active" => GuardStatus::Active,
            "limited" => GuardStatus::Limited,
            "off" => GuardStatus::Off,
            _ => return None,
        })),
        "lang" if cfg!(debug_assertions) => Some(Command::Lang(match arg.trim() {
            "id" => Language::Indonesian,
            "en" => Language::English,
            "system" => Language::System,
            _ => return None,
        })),
        "scheme" if cfg!(debug_assertions) && matches!(arg.trim(), "light" | "dark" | "system") => {
            Some(Command::Scheme(arg.trim().into()))
        }
        "allow" if cfg!(debug_assertions) && !arg.trim().is_empty() && !arg.contains(' ') => {
            Some(Command::Allow(arg.trim().into()))
        }
        "quit" if cfg!(debug_assertions) && arg.is_empty() => Some(Command::Quit),
        "screen"
            if cfg!(debug_assertions)
                && matches!(
                    arg.trim(),
                    "home"
                        | "history"
                        | "settings"
                        | "rules"
                        | "uzur"
                        | "welcome"
                        | "setup"
                        | "location"
                ) =>
        {
            Some(Command::Screen(arg.trim().into()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_ui::testsupport::temp_dir;

    #[test]
    fn second_instance_action() {
        assert_eq!(
            super::second_instance_action(&["--autostart".into()]),
            SecondAction::Wait
        );
        assert_eq!(
            super::second_instance_action(&[]),
            SecondAction::Forward("show".into())
        );
        assert_eq!(
            super::second_instance_action(&["--cmd".into(), "jump lock".into()]),
            SecondAction::Forward("jump lock".into())
        );
    }

    #[test]
    fn inbox_round_trip() {
        let d = temp_dir("inbox");
        push_inbox(&d, "show").unwrap();
        push_inbox(&d, "jump lock").unwrap();
        assert_eq!(take_inbox(&d), ["show", "jump lock"]);
        assert!(take_inbox(&d).is_empty());
    }

    #[test]
    fn parse_commands() {
        assert_eq!(parse_command("show"), Some(Command::Show));
        // Loc and Jump exist in debug builds only.
        let debug = |c: Command| cfg!(debug_assertions).then_some(c);
        assert_eq!(
            parse_command("loc -6.2088,106.8456"),
            debug(Command::Loc(-6.2088, 106.8456))
        );
        assert_eq!(parse_command("jump +5"), debug(Command::Jump("+5".into())));
        assert_eq!(
            parse_command("guard off"),
            debug(Command::Guard(GuardStatus::Off))
        );
        assert_eq!(parse_command("guard maybe"), None);
        assert_eq!(
            parse_command("lang en"),
            debug(Command::Lang(Language::English))
        );
        assert_eq!(parse_command("scheme blue"), None);
        assert_eq!(
            parse_command("allow com.google.Chrome"),
            debug(Command::Allow("com.google.Chrome".into()))
        );
        assert_eq!(parse_command("allow a b"), None);
        assert_eq!(
            parse_command("screen rules"),
            debug(Command::Screen("rules".into()))
        );
        assert_eq!(parse_command("screen proof"), None);
        assert_eq!(parse_command("quit"), debug(Command::Quit));
        assert_eq!(parse_command("loc 200,0"), None);
        assert_eq!(parse_command("delete everything"), None);
    }

    #[test]
    fn lock_is_exclusive() {
        let d = temp_dir("lock");
        let first = try_lock(&d).unwrap();
        assert!(first.is_ok());
        assert!(try_lock(&d).unwrap().is_err());
        drop(first);
        assert!(try_lock(&d).unwrap().is_ok());
    }
}
