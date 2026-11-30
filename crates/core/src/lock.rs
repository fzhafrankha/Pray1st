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

/// Five windows for `today.date` in prayer order (all keyed on that date, even Isya past
/// local midnight). Each ends at its natural boundary: Subuh->terbit, Dzuhur->Ashar,
/// Ashar->Maghrib, Maghrib->Isya, Isya->midpoint of Maghrib and tomorrow's Subuh.
/// Windows are NOT trimmed: with a large lead they may overlap, intentionally, so a user
/// who already prayed can still prove it. The Engine picks the earliest not-yet-unlocked
/// window from `windows_at`.
pub fn windows_for(
    today: &DaySchedule,
    tomorrow: &DaySchedule,
    lead_minutes: &[u32; 5],
) -> Vec<LockWindow> {
    let midnight = today.maghrib + (tomorrow.subuh - today.maghrib) / 2;
    let end = [
        today.terbit,
        today.ashar,
        today.maghrib,
        today.isya,
        midnight,
    ];
    Prayer::ALL
        .iter()
        .enumerate()
        .map(|(i, &prayer)| {
            let prayer_start = today.time(prayer);
            LockWindow {
                key: PrayerKey {
                    date: today.date,
                    prayer,
                },
                lock_start: prayer_start - Duration::minutes(lead_minutes[i].into()),
                prayer_start,
                end: end[i],
            }
        })
        .collect()
}

/// All windows with `lock_start <= now < end`, in prayer order (may be more than one).
pub fn windows_at(windows: &[LockWindow], now: DateTime<Utc>) -> Vec<&LockWindow> {
    windows
        .iter()
        .filter(|w| w.lock_start <= now && now < w.end)
        .collect()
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
        assert_eq!(w[1].end, wib(1, 15, 10));
        assert_eq!(w[3].end, wib(1, 19, 13));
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
        assert!(windows_at(&w, wib(1, 11, 34)).is_empty());
        assert_eq!(windows_at(&w, wib(1, 11, 35))[0].key.prayer, Prayer::Dzuhur);
        let both = windows_at(&w, wib(1, 15, 5));
        assert_eq!(both.len(), 2); // Dzuhur (until 15:10) + Ashar (lock 15:00)
        assert!(windows_at(&w, wib(1, 23, 2)).is_empty());
    }

    #[test]
    fn overlap_with_long_isya_lead() {
        let w = windows_for(&jakarta_day(1), &jakarta_day(2), &[10, 10, 10, 10, 70]);
        let at: Vec<Prayer> = windows_at(&w, wib(1, 18, 5))
            .iter()
            .map(|x| x.key.prayer)
            .collect();
        assert_eq!(at, [Prayer::Maghrib, Prayer::Isya]);
    }
}
