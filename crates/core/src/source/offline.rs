//! Offline fallback: astronomical calculation via `salah`.
//!
//! salah 0.7.6 `unwrap`s NaN hour angles (twilight angle never reached at high latitudes,
//! no sunrise in polar day/night), so every call runs under `catch_unwind`. Fallback chain
//! (R14): (1) method angles; (2) Seventh of the Night for Subuh/Isya; (3) both again at the
//! latitude clamped to +-65 deg. The shell must build with `panic = "unwind"` (the default).
use std::panic::catch_unwind;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use salah::{Configuration, Coordinates, Madhab, Method, Parameters, Prayer, PrayerTimes};

use crate::config::{MethodSpec, OfflineMethod};
use crate::model::{DaySchedule, Source};
use crate::source::SourceError;

/// Nearest latitude where the sun rises and sets every day of the year.
const MAX_CALC_LATITUDE: f64 = 65.0;
/// salah's sunrise/sunset altitude (-50'): resolves exactly when sunrise does.
const SUNRISE_ANGLE: f64 = 50.0 / 60.0;

/// Subuh, terbit, dzuhur, ashar, maghrib, isya.
type Times = [DateTime<Utc>; 6];

/// Ok for every finite `lat`/`lon`; Err only for non-finite input.
pub fn compute_day(
    date: NaiveDate,
    lat: f64,
    lon: f64,
    tz: Tz,
    spec: &MethodSpec,
) -> Result<DaySchedule, SourceError> {
    if !lat.is_finite() || !lon.is_finite() {
        return Err(SourceError::Parse(format!(
            "non-finite location {lat},{lon}"
        )));
    }
    let method = match spec.offline {
        OfflineMethod::Singapore => Method::Singapore,
        OfflineMethod::UmmAlQura => Method::UmmAlQura,
        OfflineMethod::MuslimWorldLeague => Method::MuslimWorldLeague,
    };
    let params = Configuration::with(method, Madhab::Shafi);
    let t = [lat, lat.clamp(-MAX_CALC_LATITUDE, MAX_CALC_LATITUDE)]
        .into_iter()
        .find_map(|la| {
            by_angles(date, la, lon, params).or_else(|| seventh_of_night(date, la, lon, params))
        })
        .ok_or_else(|| SourceError::Parse(format!("no solar times at {lat},{lon} on {date}")))?;
    let ihtiyat = Duration::minutes(spec.ihtiyat_minutes);
    Ok(DaySchedule {
        date,
        tz,
        subuh: t[0] + ihtiyat,
        terbit: t[1] - ihtiyat,
        dzuhur: t[2] + ihtiyat,
        ashar: t[3] + ihtiyat,
        maghrib: t[4] + ihtiyat,
        isya: t[5] + ihtiyat,
        source: Source::Offline,
    })
}

/// salah, with a panic meaning "not computable here".
fn prayer_times(date: NaiveDate, lat: f64, lon: f64, p: Parameters) -> Option<PrayerTimes> {
    catch_unwind(|| PrayerTimes::new(date, Coordinates::new(lat, lon), p)).ok()
}

fn by_angles(date: NaiveDate, lat: f64, lon: f64, p: Parameters) -> Option<Times> {
    let t = prayer_times(date, lat, lon, p)?;
    let v = [
        Prayer::Fajr,
        Prayer::Sunrise,
        Prayer::Dhuhr,
        Prayer::Asr,
        Prayer::Maghrib,
        Prayer::Isha,
    ]
    .map(|x| t.time(x));
    v.is_sorted().then_some(v)
}

/// Subuh = sunrise - night/7, Isya = sunset + night/7 (night = sunset to next sunrise).
fn seventh_of_night(date: NaiveDate, lat: f64, lon: f64, mut p: Parameters) -> Option<Times> {
    p.fajr_angle = SUNRISE_ANGLE;
    p.isha_interval = 1; // skip the Isya angle; replaced below
    let today = prayer_times(date, lat, lon, p)?;
    let tomorrow = prayer_times(date.succ_opt()?, lat, lon, p)?;
    let (sunrise, sunset) = (today.time(Prayer::Sunrise), today.time(Prayer::Maghrib));
    let night = tomorrow.time(Prayer::Sunrise) - sunset;
    if night <= Duration::zero() || night >= Duration::days(1) {
        return None;
    }
    let v = [
        sunrise - night / 7,
        sunrise,
        today.time(Prayer::Dhuhr),
        today.time(Prayer::Asr),
        sunset,
        sunset + night / 7,
    ];
    v.is_sorted().then_some(v)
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

    fn assert_chronological(d: &DaySchedule) {
        let v = [d.subuh, d.terbit, d.dzuhur, d.ashar, d.maghrib, d.isya];
        assert!(v.is_sorted() && v[0] < v[5], "not chronological: {d:?}");
    }

    fn day(y: i32, m: u32, dd: u32, lat: f64, lon: f64, tz: Tz) -> DaySchedule {
        let spec = Config::embedded().method_for("XX").clone();
        compute_day(
            NaiveDate::from_ymd_opt(y, m, dd).unwrap(),
            lat,
            lon,
            tz,
            &spec,
        )
        .unwrap()
    }

    #[test]
    fn london_midsummer_uses_seventh_of_night() {
        let d = day(2026, 6, 21, 51.5074, -0.1278, chrono_tz::Europe::London);
        assert_chronological(&d);
        // 13:02 BST = 12:02 UTC
        let want = Utc.with_ymd_and_hms(2026, 6, 21, 12, 2, 0).unwrap();
        assert!(
            (d.dzuhur - want).num_minutes().abs() <= 10,
            "{:?}",
            d.dzuhur
        );
    }

    #[test]
    fn european_summer_cities_compute() {
        for (lat, lon) in [(48.8566, 2.3522), (52.3676, 4.9041), (59.9139, 10.7522)] {
            assert_chronological(&day(2026, 6, 21, lat, lon, chrono_tz::Europe::Paris));
        }
    }

    #[test]
    fn tromso_polar_night_and_midnight_sun_compute() {
        for (m, dd) in [(12, 1), (6, 21)] {
            assert_chronological(&day(2026, m, dd, 69.6492, 18.9553, chrono_tz::Europe::Oslo));
        }
    }

    #[test]
    fn far_from_utc_auckland() {
        let d = day(2026, 12, 1, -36.85, 174.76, chrono_tz::Pacific::Auckland);
        assert_chronological(&d);
        let local = d.dzuhur.with_timezone(&d.tz);
        assert_eq!(local.date_naive(), d.date);
    }

    #[test]
    fn non_finite_coordinates_are_err() {
        let spec = Config::embedded().method_for("XX").clone();
        let date = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert!(compute_day(date, f64::NAN, 0.0, Tz::UTC, &spec).is_err());
    }
}
