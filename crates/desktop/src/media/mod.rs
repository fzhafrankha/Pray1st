//! Media stay paused while a prayer is due (user decision, plan task 7b revised): from the
//! prayer time of the locked prayer until it is proven or its lock window ends, every player is
//! paused, and paused again whenever playback starts during that span; never resumed. The span
//! is `pray1st_ui::view::media_hold`, so there is no pause in uzur, for a prayer recorded jamak
//! or before the prayer time.
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Duration, Utc};
use pray1st_core::{LockPhase, PrayerKey};
use pray1st_ui::view::media_hold;

use crate::config::MediaConfig;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
use linux as os;
#[cfg(target_os = "macos")]
use macos as os;
#[cfg(windows)]
use windows as os;
#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
mod os {
    pub fn pause_all() -> usize {
        log::info!("media: pause unavailable");
        0
    }
    pub fn repause() -> usize {
        0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaAction {
    None,
    /// The span began: PAUSE every player.
    Pause,
    /// Inside the span: pause whatever plays again.
    Repause,
}

/// The span being held and when players were last paused or checked.
#[derive(Debug, Default)]
pub struct MediaHold {
    held: Option<(PrayerKey, DateTime<Utc>)>,
}

impl MediaHold {
    pub fn tick(
        &mut self,
        phase: &LockPhase,
        now: DateTime<Utc>,
        cfg: &MediaConfig,
    ) -> MediaAction {
        let key = match phase {
            LockPhase::Locked { key, .. } if cfg.pause_at_prayer && media_hold(phase, now) => *key,
            _ => {
                self.held = None;
                return MediaAction::None;
            }
        };
        let every = Duration::seconds(cfg.repause_secs);
        let action = match self.held {
            Some((k, _)) if k != key => MediaAction::Pause,
            None => MediaAction::Pause,
            // A clock set back (debug reset) checks at once.
            Some((_, last)) if now >= last && now - last < every => return MediaAction::None,
            Some(_) => MediaAction::Repause,
        };
        self.held = Some((key, now));
        action
    }
}

/// One OS call at a time; a slow call skips the next ticks instead of piling up threads.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Runs `action` on a background thread (off the main thread and the Engine mutex).
/// `PRAY1ST_MEDIA_DRY` (debug builds, QA): only logs, and reads the play state (read-only).
pub fn run(action: MediaAction) {
    if action == MediaAction::None || BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("media".into())
        .spawn(move || {
            let call = move || {
                if cfg!(debug_assertions) && std::env::var_os("PRAY1ST_MEDIA_DRY").is_some() {
                    #[cfg(target_os = "macos")]
                    log::info!("media: dry {action:?} playing={:?}", macos::is_playing());
                    #[cfg(not(target_os = "macos"))]
                    log::info!("media: dry {action:?}");
                } else if action == MediaAction::Pause {
                    os::pause_all();
                } else {
                    os::repause();
                }
            };
            if std::panic::catch_unwind(call).is_err() {
                log::error!("media: pause panicked");
            }
            BUSY.store(false, Ordering::Release);
        });
    if let Err(e) = spawned {
        BUSY.store(false, Ordering::Release);
        log::error!("media: no thread: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_core::testutil::wib;
    use pray1st_ui::testsupport::linked_engine;

    #[test]
    fn media_held_from_prayer_time_until_proof() {
        let mut e = linked_engine();
        let cfg = crate::config::DesktopConfig::embedded().media;
        let mut m = MediaHold::default();
        let mut at =
            |e: &mut pray1st_core::Engine, t| m.tick(&e.snapshot(t).unwrap().phase, t, &cfg);
        // Lock on, prayer time not yet.
        assert_eq!(at(&mut e, wib(1, 11, 40)), MediaAction::None);
        assert_eq!(at(&mut e, wib(1, 11, 45)), MediaAction::Pause);
        let s = |n| wib(1, 11, 45) + Duration::seconds(n);
        assert_eq!(at(&mut e, s(1)), MediaAction::None);
        assert_eq!(at(&mut e, s(3)), MediaAction::Repause);
        assert_eq!(at(&mut e, s(4)), MediaAction::None);
        // Woken from sleep long after the prayer time: still paused again (whole span).
        assert_eq!(at(&mut e, wib(1, 13, 0)), MediaAction::Repause);
        e.press_done(false, wib(1, 13, 1)).unwrap();
        assert_eq!(at(&mut e, wib(1, 13, 2)), MediaAction::None);
        // Proven: nothing more for Dzuhur; the next prayer pauses afresh.
        assert_eq!(at(&mut e, wib(1, 15, 10)), MediaAction::Pause);
    }

    #[test]
    fn media_not_held_in_uzur_after_jamak_or_when_off() {
        let mut cfg = crate::config::DesktopConfig::embedded().media;
        let mut e = linked_engine();
        e.set_uzur(true, wib(1, 9, 0)).unwrap();
        let ph = e.snapshot(wib(1, 11, 45)).unwrap().phase;
        assert_eq!(
            MediaHold::default().tick(&ph, wib(1, 11, 45), &cfg),
            MediaAction::None
        );
        let mut e = linked_engine();
        e.press_done(true, wib(1, 11, 50)).unwrap();
        let ph = e.snapshot(wib(1, 15, 10)).unwrap().phase;
        assert_eq!(
            MediaHold::default().tick(&ph, wib(1, 15, 10), &cfg),
            MediaAction::None
        );
        let ph = linked_engine().snapshot(wib(1, 11, 45)).unwrap().phase;
        cfg.pause_at_prayer = false;
        assert_eq!(
            MediaHold::default().tick(&ph, wib(1, 11, 45), &cfg),
            MediaAction::None
        );
    }
}
