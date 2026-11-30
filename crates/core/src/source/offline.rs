//! Offline fallback: astronomical calculation via `salah`.
use chrono::{Duration, NaiveDate};
use chrono_tz::Tz;
use salah::{Configuration, Coordinates, Madhab, Method, Prayer, PrayerSchedule};

use crate::config::{MethodSpec, OfflineMethod};
use crate::model::{DaySchedule, Source};
use crate::source::SourceError;

pub fn compute_day(
    date: NaiveDate,
    lat: f64,
    lon: f64,
    tz: Tz,
    spec: &MethodSpec,
) -> Result<DaySchedule, SourceError> {
    let method = match spec.offline {
        OfflineMethod::Singapore => Method::Singapore,
        OfflineMethod::UmmAlQura => Method::UmmAlQura,
        OfflineMethod::MuslimWorldLeague => Method::MuslimWorldLeague,
    };
    let t = PrayerSchedule::new()
        .on(date)
        .for_location(Coordinates::new(lat, lon))
        .with_configuration(Configuration::with(method, Madhab::Shafi))
        .calculate()
        .map_err(SourceError::Parse)?;
    let ihtiyat = Duration::minutes(spec.ihtiyat_minutes);
    Ok(DaySchedule {
        date,
        tz,
        subuh: t.time(Prayer::Fajr) + ihtiyat,
        terbit: t.time(Prayer::Sunrise) - ihtiyat,
        dzuhur: t.time(Prayer::Dhuhr) + ihtiyat,
        ashar: t.time(Prayer::Asr) + ihtiyat,
        maghrib: t.time(Prayer::Maghrib) + ihtiyat,
        isya: t.time(Prayer::Isha) + ihtiyat,
        source: Source::Offline,
    })
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::*;
    use crate::config::Config;
    use crate::model::ALL;
    use crate::testutil::jakarta_day;

    #[test]
    fn jakarta_offline_close_to_kemenag() {
        let spec = Config::embedded().method_for("ID").clone();
        let d = compute_day(
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            -6.2088,
            106.8456,
            chrono_tz::Asia::Jakarta,
            &spec,
        )
        .unwrap();
        let k = jakarta_day(1);
        for p in ALL {
            assert!((d.time(p) - k.time(p)).num_minutes().abs() <= 3, "{p:?}");
        }
        assert!((d.terbit - k.terbit).num_minutes().abs() <= 3);
        assert_eq!(d.source, Source::Offline);
    }

    #[test]
    fn makkah_offline_close_to_umm_al_qura() {
        let spec = Config::embedded().method_for("SA").clone();
        let d = compute_day(
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            21.4225,
            39.8262,
            chrono_tz::Asia::Riyadh,
            &spec,
        )
        .unwrap();
        assert!(
            (d.dzuhur - Utc.with_ymd_and_hms(2026, 12, 1, 9, 10, 0).unwrap())
                .num_minutes()
                .abs()
                <= 2
        );
        assert!(
            (d.isya - Utc.with_ymd_and_hms(2026, 12, 1, 16, 7, 0).unwrap())
                .num_minutes()
                .abs()
                <= 2
        );
    }
}
