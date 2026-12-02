//! Enforcement: hide (never close) the user's locked apps while a lock is on. Decisions here are
//! host-tested; OS calls sit behind `Enforcer` (`macos.rs`; others `fallback.rs` until plan
//! tasks 12/13).
use pray1st_core::store::StoreError;
use pray1st_core::{LockPhase, PrayerKey};

use crate::dview::GuardStatus;
use crate::overlay::Front;

#[cfg(not(target_os = "macos"))]
mod fallback;
#[cfg(target_os = "macos")]
mod macos;

/// The app in front. `regular == false`: a macOS menu-bar agent or background app (never
/// locked); always `true` on Windows/Linux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontApp {
    pub id: String,
    pub regular: bool,
}

/// How the OS names Pray1st itself (bundle id / executable).
#[cfg(target_os = "macos")]
pub const OWN_ID: &str = "id.pray1st.desktop";
#[cfg(windows)]
pub const OWN_ID: &str = "pray1st-desktop.exe";
#[cfg(not(any(target_os = "macos", windows)))]
pub const OWN_ID: &str = "pray1st-desktop";

pub trait Enforcer {
    /// Starts watching the front app; `on_front` runs on the main thread.
    fn start(&mut self, on_front: Box<dyn Fn(FrontApp)>) -> GuardStatus;
    fn frontmost(&self) -> Option<FrontApp>;
    /// Hides every running regular app for which `locked(id)` is true; returns how many hide
    /// requests went out (the outcome is logged per app as `enforce: hide <id> ok|failed`).
    fn sweep(&self, locked: &dyn Fn(&str) -> bool) -> usize;
    /// Hides (macOS) or minimizes the app `id`; `true` when a running instance was asked.
    fn push_away(&self, id: &str) -> bool;
    fn can_detect_front(&self) -> bool;
}

pub fn backend() -> Box<dyn Enforcer> {
    #[cfg(target_os = "macos")]
    return Box::new(macos::MacEnforcer::default());
    #[cfg(not(target_os = "macos"))]
    return Box::new(fallback::Unsupported);
}

/// Fail-closed: a store error locks the app, except Pray1st itself and non-regular apps
/// (always-allowed apps never reach the store, see `Engine::is_app_locked`).
pub fn front_kind(app: &FrontApp, own_id: &str, locked: Result<bool, StoreError>) -> Front {
    if app.id == own_id {
        Front::Own
    } else if !app.regular {
        Front::Allowed
    } else {
        match locked {
            Ok(false) => Front::Allowed,
            Ok(true) | Err(_) => Front::Locked,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    None,
    Started(PrayerKey),
    Ended,
}

/// Lock start/end between two ticks (also across sleep: the first tick after waking sees it).
pub fn transition(prev: Option<PrayerKey>, phase: &LockPhase) -> Transition {
    match (prev, phase) {
        (p, LockPhase::Locked { key, .. }) if p != Some(*key) => Transition::Started(*key),
        (Some(_), LockPhase::Free) => Transition::Ended,
        _ => Transition::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::desktop_app_jakarta;
    use pray1st_core::Prayer;
    use pray1st_core::testutil::wib;
    use pray1st_ui::testsupport::{linked_engine, temp_dir};

    #[cfg(target_os = "macos")]
    #[test]
    fn system_and_agent_apps_are_never_pushed() {
        let a = desktop_app_jakarta(&temp_dir("front"));
        let now = wib(1, 11, 40);
        let f = |id: &str, regular| {
            front_kind(
                &FrontApp {
                    id: id.into(),
                    regular,
                },
                OWN_ID,
                a.is_locked_app(id, now),
            )
        };
        assert_eq!(f("id.pray1st.desktop", true), Front::Own);
        assert_eq!(f("com.apple.finder", true), Front::Allowed);
        assert_eq!(f("com.apple.FaceTime", true), Front::Allowed);
        assert_eq!(f("com.example.menubar", false), Front::Allowed);
        assert_eq!(f("com.apple.TextEdit", true), Front::Locked);
        assert_eq!(f("com.apple.systempreferences", true), Front::Allowed); // user decision 4
        // Outside the lock nothing is locked.
        assert_eq!(
            a.is_locked_app("com.apple.TextEdit", wib(1, 9, 0)).ok(),
            Some(false)
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn store_error_locks_user_choice_only() {
        let err = || Err(StoreError::Corrupt("x".into()));
        let app = |id: &str, regular| FrontApp {
            id: id.into(),
            regular,
        };
        assert_eq!(
            front_kind(
                &app("com.apple.TextEdit", true),
                "id.pray1st.desktop",
                err()
            ),
            Front::Locked
        );
        assert_eq!(
            front_kind(
                &app("id.pray1st.desktop", true),
                "id.pray1st.desktop",
                err()
            ),
            Front::Own
        );
        assert_eq!(
            front_kind(
                &app("com.example.menubar", false),
                "id.pray1st.desktop",
                err()
            ),
            Front::Allowed
        );
        // always_allowed never reaches the store: the Engine answers Ok(false) first.
        let a = desktop_app_jakarta(&temp_dir("front-err"));
        assert!(!a.is_locked_app("com.apple.finder", wib(1, 11, 40)).unwrap());
    }

    #[test]
    fn transition_after_sleep_gap() {
        let mut e = linked_engine();
        let locked_key = |p: LockPhase| match p {
            LockPhase::Locked { key, .. } => key,
            LockPhase::Free => panic!("not locked"),
        };
        let dz = locked_key(e.snapshot(wib(1, 11, 40)).unwrap().phase);
        // Asleep 09:00 -> awake 11:40: the first tick after waking sees Started.
        assert_eq!(
            transition(None, &e.snapshot(wib(1, 11, 40)).unwrap().phase),
            Transition::Started(dz)
        );
        assert_eq!(
            transition(Some(dz), &e.snapshot(wib(1, 11, 41)).unwrap().phase),
            Transition::None
        );
        // Asleep 11:40 -> awake 15:20 (past the Dzuhur end, the Ashar lock already running).
        let t = transition(Some(dz), &e.snapshot(wib(1, 15, 20)).unwrap().phase);
        assert!(matches!(t, Transition::Started(k) if k.prayer == Prayer::Ashar));
        // Isya ends around midnight; 01:00 the next day is free.
        let ashar = locked_key(e.snapshot(wib(1, 15, 20)).unwrap().phase);
        assert_eq!(
            transition(Some(ashar), &e.snapshot(wib(2, 1, 0)).unwrap().phase),
            Transition::Ended
        );
        assert_eq!(
            transition(None, &e.snapshot(wib(2, 1, 0)).unwrap().phase),
            Transition::None
        );
    }
}
