use chrono::NaiveDate;
use chrono_tz::Tz;
use serde::Deserialize;

use super::{SourceError, chronological, local_to_utc};
use crate::http::HttpGet;
use crate::model::{DaySchedule, Source};

#[derive(Deserialize)]
struct Resp {
    data: Vec<Day>,
}

#[derive(Deserialize)]
struct Day {
    timings: Timings,
    date: DateInfo,
    meta: Meta,
}

#[derive(Deserialize)]
struct Timings {
    #[serde(rename = "Fajr")]
    fajr: String,
    #[serde(rename = "Sunrise")]
    sunrise: String,
    #[serde(rename = "Dhuhr")]
    dhuhr: String,
    #[serde(rename = "Asr")]
    asr: String,
    #[serde(rename = "Maghrib")]
    maghrib: String,
    #[serde(rename = "Isha")]
    isha: String,
}

#[derive(Deserialize)]
struct DateInfo {
    gregorian: Gregorian,
}

#[derive(Deserialize)]
struct Gregorian {
    date: String,
}

#[derive(Deserialize)]
struct Meta {
    timezone: String,
}

/// URL: `{base}/calendar/{year}/{month}?latitude={lat}&longitude={lon}&method={id}`.
/// Month is NOT padded; lat/lon are rounded to 2 decimals (~1 km, R16: 21.4225 -> "21.42").
pub fn fetch_month(
    http: &dyn HttpGet,
    base: &str,
    lat: f64,
    lon: f64,
    method_id: u32,
    year: i32,
    month: u32,
) -> Result<Vec<DaySchedule>, SourceError> {
    let body = http.get(&format!(
        "{base}/calendar/{year}/{month}?latitude={lat:.2}&longitude={lon:.2}&method={method_id}"
    ))?;
    let resp: Resp = serde_json::from_str(&body).map_err(|e| SourceError::Parse(e.to_string()))?;
    let days =
        resp.data
            .iter()
            .map(|d| {
                let tz: Tz = d.meta.timezone.parse().map_err(|_| {
                    SourceError::Parse(format!("bad timezone {:?}", d.meta.timezone))
                })?;
                let date = NaiveDate::parse_from_str(&d.date.gregorian.date, "%d-%m-%Y")
                    .map_err(|e| SourceError::Parse(format!("bad date: {e}")))?;
                let t = |s: &str| local_to_utc(tz, date, s.split(' ').next().unwrap_or(s));
                chronological(DaySchedule {
                    date,
                    tz,
                    subuh: t(&d.timings.fajr)?,
                    terbit: t(&d.timings.sunrise)?,
                    dzuhur: t(&d.timings.dhuhr)?,
                    ashar: t(&d.timings.asr)?,
                    maghrib: t(&d.timings.maghrib)?,
                    isya: t(&d.timings.isha)?,
                    source: Source::Aladhan,
                })
            })
            .collect::<Result<Vec<_>, SourceError>>()?;
    if days.is_empty() {
        return Err(SourceError::Unavailable);
    }
    Ok(days)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::FakeHttp;
    use chrono::{TimeZone, Utc};

    #[test]
    fn parses_makkah_month() {
        let url = "https://y/calendar/2026/12?latitude=21.42&longitude=39.83&method=4";
        let http = FakeHttp::with(
            url,
            include_str!("../../tests/fixtures/aladhan_makkah_2026_12.json"),
        );
        let days = fetch_month(&http, "https://y", 21.4225, 39.8262, 4, 2026, 12).unwrap();
        assert_eq!(days[0].tz, chrono_tz::Asia::Riyadh);
        assert_eq!(
            days[0].dzuhur,
            Utc.with_ymd_and_hms(2026, 12, 1, 9, 10, 0).unwrap()
        );
        assert_eq!(
            days[1].isya,
            Utc.with_ymd_and_hms(2026, 12, 2, 16, 8, 0).unwrap()
        );
        assert_eq!(days[0].source, Source::Aladhan);
        let d = |h, m| Utc.with_ymd_and_hms(2026, 12, 1, h, m, 0).unwrap();
        assert_eq!(days[0].subuh, d(2, 21));
        assert_eq!(days[0].terbit, d(3, 42));
        assert_eq!(days[0].ashar, d(12, 16));
        assert_eq!(days[0].maghrib, d(14, 37));
        assert_eq!(days[0].isya, d(16, 7));
    }

    const URL: &str = "https://y/calendar/2026/12?latitude=21.42&longitude=39.83&method=4";
    const FIXTURE: &str = include_str!("../../tests/fixtures/aladhan_makkah_2026_12.json");

    fn run(body: &str) -> Result<Vec<DaySchedule>, SourceError> {
        fetch_month(
            &FakeHttp::with(URL, body),
            "https://y",
            21.4225,
            39.8262,
            4,
            2026,
            12,
        )
    }

    #[test]
    fn missing_prayer_field_is_parse_error() {
        let body = FIXTURE.replacen("\"Asr\":\"15:16 (+03)\",", "", 1);
        assert!(matches!(run(&body), Err(SourceError::Parse(_))));
    }

    #[test]
    fn bad_timezone_is_parse_error() {
        let body = FIXTURE.replacen("Asia/Riyadh", "Mars/Olympus", 1);
        assert!(matches!(run(&body), Err(SourceError::Parse(_))));
    }

    #[test]
    fn dash_time_is_parse_error() {
        let body = FIXTURE.replacen("\"12:10 (+03)\"", "\"-\"", 1);
        assert!(matches!(run(&body), Err(SourceError::Parse(_))));
    }

    #[test]
    fn empty_data_is_unavailable() {
        assert!(matches!(
            run(r#"{"code":200,"data":[]}"#),
            Err(SourceError::Unavailable)
        ));
    }

    #[test]
    fn month_is_not_padded_in_url() {
        let http = FakeHttp::with(
            "https://y/calendar/2027/1?latitude=1.00&longitude=2.00&method=4",
            FIXTURE,
        );
        assert!(fetch_month(&http, "https://y", 1.0, 2.0, 4, 2027, 1).is_ok());
    }

    #[test]
    fn coordinates_are_rounded_to_two_decimals_in_url() {
        // R16: never send the exact GPS fix to a third party.
        let http = FakeHttp::with(
            "https://y/calendar/2026/12?latitude=-6.21&longitude=106.85&method=20",
            FIXTURE,
        );
        assert!(fetch_month(&http, "https://y", -6.2088, 106.8456, 20, 2026, 12).is_ok());
    }

    #[test]
    fn out_of_order_times_are_parse_error() {
        let body = FIXTURE.replacen("\"12:10 (+03)\"", "\"16:10 (+03)\"", 1);
        assert!(matches!(run(&body), Err(SourceError::Parse(_))));
    }

    #[test]
    fn isya_after_midnight_rolls_to_next_day() {
        // High latitudes: Isya past local midnight is printed on the same date.
        let body = FIXTURE.replacen("\"19:07 (+03)\"", "\"00:30 (+03)\"", 1);
        let days = run(&body).unwrap();
        assert_eq!(
            days[0].isya,
            Utc.with_ymd_and_hms(2026, 12, 1, 21, 30, 0).unwrap()
        );
    }
}
