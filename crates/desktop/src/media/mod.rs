//! Media pause when the prayer time begins (user decision 1): every player is paused once per
//! locked prayer, never resumed. The rule follows the lock phase, so there is no pause in uzur,
//! for a prayer already recorded (jamak) or when waking up past `late_grace_secs`.
use chrono::{DateTime, Duration, Utc};
use pray1st_core::{LockPhase, PrayerKey};

use crate::config::MediaConfig;

#[cfg(not(target_os = "macos"))]
mod fallback;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
use fallback as os;
#[cfg(target_os = "macos")]
use macos as os;

/// The locked prayer whose time began less than `grace` ago and was not paused for yet.
pub fn media_pause_due(
    phase: &LockPhase,
    now: DateTime<Utc>,
    grace: Duration,
    last: Option<PrayerKey>,
) -> Option<PrayerKey> {
    match phase {
        LockPhase::Locked {
            key, prayer_start, ..
        } if *prayer_start <= now && now < *prayer_start + grace && last != Some(*key) => {
            Some(*key)
        }
        _ => None,
    }
}

// shortcut: `last` lives in memory, so restarting inside the grace can pause once more; keep
// the last key in prefs if that ever bothers anyone.
#[derive(Debug, Default)]
pub struct MediaPauser {
    last: Option<PrayerKey>,
}

impl MediaPauser {
    /// `true`: call `pause_all` now (off the main thread).
    pub fn tick(&mut self, phase: &LockPhase, now: DateTime<Utc>, cfg: &MediaConfig) -> bool {
        if !cfg.pause_at_prayer {
            return false;
        }
        let grace = Duration::seconds(cfg.late_grace_secs);
        match media_pause_due(phase, now, grace, self.last) {
            Some(k) => {
                self.last = Some(k);
                true
            }
            None => false,
        }
    }
}

/// Sends PAUSE (never play/pause toggle) to the media players; returns how many accepted.
/// Logs `media: paused <n>` or `media: pause unavailable`.
pub fn pause_all() -> usize {
    os::pause_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_core::testutil::wib;
    use pray1st_core::{Engine, Prayer};
    use pray1st_ui::testsupport::linked_engine;

    #[test]
    fn media_pauses_once_at_prayer_time() {
        let mut e = linked_engine();
        let g = Duration::seconds(120);
        let ph = |e: &mut Engine, h, m| e.snapshot(wib(1, h, m)).unwrap().phase;
        // Lock on, prayer time not yet.
        assert_eq!(
            media_pause_due(&ph(&mut e, 11, 40), wib(1, 11, 40), g, None),
            None
        );
        let dz = media_pause_due(&ph(&mut e, 11, 45), wib(1, 11, 45), g, None).unwrap();
        assert_eq!(dz.prayer, Prayer::Dzuhur);
        // Once only.
        assert_eq!(
            media_pause_due(&ph(&mut e, 11, 46), wib(1, 11, 46), g, Some(dz)),
            None
        );
        // Stale (woke up from sleep).
        assert_eq!(
            media_pause_due(&ph(&mut e, 11, 48), wib(1, 11, 48), g, None),
            None
        );
    }

    #[test]
    fn media_not_paused_in_uzur_or_after_jamak() {
        let g = Duration::seconds(120);
        let mut e = linked_engine();
        e.set_uzur(true, wib(1, 9, 0)).unwrap();
        let s = e.snapshot(wib(1, 11, 45)).unwrap();
        assert_eq!(media_pause_due(&s.phase, wib(1, 11, 45), g, None), None);
        let mut e = linked_engine();
        e.press_done(true, wib(1, 11, 50)).unwrap();
        let s = e.snapshot(wib(1, 15, 10)).unwrap();
        assert_eq!(media_pause_due(&s.phase, wib(1, 15, 10), g, None), None);
    }

    #[test]
    fn pauser_follows_config() {
        let mut e = linked_engine();
        let phase = e.snapshot(wib(1, 11, 45)).unwrap().phase;
        let mut cfg = crate::config::DesktopConfig::embedded().media;
        let mut p = MediaPauser::default();
        assert!(p.tick(&phase, wib(1, 11, 45), &cfg));
        assert!(!p.tick(&phase, wib(1, 11, 46), &cfg));
        cfg.pause_at_prayer = false;
        assert!(!MediaPauser::default().tick(&phase, wib(1, 11, 45), &cfg));
    }
}
