//! Lock windows: per-prayer intervals during which the screen is locked.
use chrono::{DateTime, Duration, Utc};

use crate::model::{DaySchedule, Prayer};
use crate::records::PrayerKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockWindow {
    pub key: PrayerKey,
    pub lock_start: DateTime<Utc>,
    pub prayer_start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// Five windows for `today.date` (all keyed on that date, even Isya past local midnight).
/// Natural ends: Subuh->terbit, Dzuhur->Ashar, Ashar->Maghrib, Maghrib->Isya,
/// Isya->midpoint of Maghrib and tomorrow's Subuh. Each end is trimmed to the next
/// window's `lock_start` (Isya: tomorrow's Subuh minus `lead_minutes[0]`), but never
/// below its own `prayer_start`; with an extreme lead the next lock may therefore begin
/// before this window ends. Windows stay ordered and non-empty (`end >= prayer_start`).
pub fn windows_for(
    today: &DaySchedule,
    tomorrow: &DaySchedule,
    lead_minutes: &[u32; 5],
) -> Vec<LockWindow> {
    let lock_start = |s: &DaySchedule, i: usize| {
        s.time(Prayer::ALL[i]) - Duration::minutes(lead_minutes[i].into())
    };
    let midnight = today.maghrib + (tomorrow.subuh - today.maghrib) / 2;
    let natural_end = [
        today.terbit,
        today.ashar,
        today.maghrib,
        today.isya,
        midnight,
    ];
    (0..5)
        .map(|i| {
            let prayer = Prayer::ALL[i];
            let prayer_start = today.time(prayer);
            let next_lock = if i < 4 {
                lock_start(today, i + 1)
            } else {
                lock_start(tomorrow, 0)
            };
            LockWindow {
                key: PrayerKey {
                    date: today.date,
                    prayer,
                },
                lock_start: lock_start(today, i),
                prayer_start,
                end: natural_end[i].min(next_lock).max(prayer_start),
            }
        })
        .collect()
}

/// First window with `lock_start <= now < end`.
pub fn active_window(windows: &[LockWindow], now: DateTime<Utc>) -> Option<&LockWindow> {
    windows.iter().find(|w| w.lock_start <= now && now < w.end)
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::testutil::{jakarta_day, wib};

    #[test]
    fn jakarta_windows() {
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[10; 5]);
        assert_eq!(w[0].lock_start, wib(1, 3, 56));
        assert_eq!(w[0].end, wib(1, 5, 25));
        assert_eq!(w[1].prayer_start, wib(1, 11, 45));
        assert_eq!(w[1].end, wib(1, 15, 0));
        assert_eq!(w[3].end, wib(1, 19, 3));
        assert_eq!(w[4].end, wib(1, 23, 2));
        assert_eq!(w[4].key.date, NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
    }

    #[test]
    fn per_prayer_lead() {
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[0, 30, 10, 10, 10]);
        assert_eq!(w[0].lock_start, wib(1, 4, 6));
        assert_eq!(w[1].lock_start, wib(1, 11, 15));
    }

    #[test]
    fn active_at() {
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[10; 5]);
        assert!(active_window(&w, wib(1, 11, 34)).is_none());
        assert_eq!(
            active_window(&w, wib(1, 11, 35)).unwrap().key.prayer,
            Prayer::Dzuhur
        );
        assert!(active_window(&w, wib(1, 23, 2)).is_none());
    }

    #[test]
    fn extreme_lead_never_ends_before_prayer_start() {
        // Ashar lead 240 -> lock 11:10, before Dzuhur prayer 11:45.
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[10, 10, 240, 10, 10]);
        assert_eq!(w[2].lock_start, wib(1, 11, 10));
        assert_eq!(w[1].end, wib(1, 11, 45)); // max(11:10, 11:45)
        assert!(
            w.iter()
                .all(|x| x.lock_start <= x.prayer_start && x.prayer_start <= x.end)
        );
    }
}
