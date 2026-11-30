use chrono::{DateTime, Utc};

use crate::lock::LockWindow;
use crate::records::PrayerKey;

#[derive(Debug, Clone, PartialEq)]
pub struct Countdown {
    pub next: PrayerKey,
    pub prayer_at: DateTime<Utc>,
    pub until_prayer: chrono::Duration,
    /// None once the lock has started, or (set by `Engine`) when this window will not lock:
    /// already unlocked on this device (e.g. jamak) or uzur is on.
    pub until_lock: Option<chrono::Duration>,
}

/// First window (slice order) whose prayer has not started yet.
pub fn countdown(windows: &[LockWindow], now: DateTime<Utc>) -> Option<Countdown> {
    let w = windows.iter().find(|w| w.prayer_start > now)?;
    Some(Countdown {
        next: w.key,
        prayer_at: w.prayer_start,
        until_prayer: w.prayer_start - now,
        until_lock: (w.lock_start > now).then(|| w.lock_start - now),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lock::windows_for;
    use crate::model::Prayer;
    use crate::testutil::{jakarta_day, wib};

    #[test]
    fn countdown_before_dzuhur() {
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[10; 5]);
        let c = countdown(&w, wib(1, 11, 21)).unwrap();
        assert_eq!(c.next.prayer, Prayer::Dzuhur);
        assert_eq!(c.until_prayer.num_minutes(), 24);
        assert_eq!(c.until_lock.unwrap().num_minutes(), 14);
    }

    #[test]
    fn countdown_inside_lock() {
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[10; 5]);
        let c = countdown(&w, wib(1, 11, 40)).unwrap();
        assert_eq!(c.next.prayer, Prayer::Dzuhur);
        assert_eq!(c.until_lock, None);
        assert_eq!(c.until_prayer.num_minutes(), 5);
    }

    #[test]
    fn countdown_after_last_window_is_none() {
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[10; 5]);
        assert_eq!(countdown(&w, wib(3, 0, 0)), None);
    }

    #[test]
    fn countdown_exactly_at_prayer_start_picks_next() {
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[10; 5]);
        let c = countdown(&w, wib(1, 11, 45)).unwrap();
        assert_eq!(c.next.prayer, Prayer::Ashar);
    }
}
