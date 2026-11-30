use chrono::NaiveDate;
use chrono_tz::Tz;
use serde::Deserialize;

use super::{SourceError, chronological, local_to_utc};
use crate::http::HttpGet;
use crate::model::{DaySchedule, Source};

#[derive(Deserialize)]
struct Resp {
    status: bool,
    data: Option<Data>,
}

#[derive(Deserialize)]
struct Data {
    jadwal: Vec<Day>,
}

#[derive(Deserialize)]
struct Day {
    date: String,
    subuh: String,
    terbit: String,
    dzuhur: String,
    ashar: String,
    maghrib: String,
    isya: String,
}

/// URL: `{base}/sholat/jadwal/{kabkota_id}/{year}/{month:02}` (month zero-padded, e.g. `/2026/12`, `/2027/01`).
pub fn fetch_month(
    http: &dyn HttpGet,
    base: &str,
    kabkota_id: &str,
    year: i32,
    month: u32,
    tz: Tz,
) -> Result<Vec<DaySchedule>, SourceError> {
    let body = http.get(&format!(
        "{base}/sholat/jadwal/{kabkota_id}/{year}/{month:02}"
    ))?;
    let resp: Resp = serde_json::from_str(&body).map_err(|e| SourceError::Parse(e.to_string()))?;
    if !resp.status {
        return Err(SourceError::Unavailable);
    }
    let data = resp
        .data
        .ok_or_else(|| SourceError::Parse("missing data".into()))?;
    let days = data
        .jadwal
        .iter()
        .map(|d| {
            let date = NaiveDate::parse_from_str(&d.date, "%Y-%m-%d")
                .map_err(|e| SourceError::Parse(format!("bad date {:?}: {e}", d.date)))?;
            chronological(DaySchedule {
                date,
                tz,
                subuh: local_to_utc(tz, date, &d.subuh)?,
                terbit: local_to_utc(tz, date, &d.terbit)?,
                dzuhur: local_to_utc(tz, date, &d.dzuhur)?,
                ashar: local_to_utc(tz, date, &d.ashar)?,
                maghrib: local_to_utc(tz, date, &d.maghrib)?,
                isya: local_to_utc(tz, date, &d.isya)?,
                source: Source::MyQuran,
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
    use crate::testutil::{FakeHttp, wib};

    const URL: &str = "https://x/sholat/jadwal/1301/2026/12";

    #[test]
    fn parses_jakarta_month() {
        let http = FakeHttp::with(
            URL,
            include_str!("../../tests/fixtures/myquran_1301_2026_12.json"),
        );
        let days = fetch_month(
            &http,
            "https://x",
            "1301",
            2026,
            12,
            chrono_tz::Asia::Jakarta,
        )
        .unwrap();
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].dzuhur, wib(1, 11, 45));
        assert_eq!(days[1].maghrib, wib(2, 17, 59));
        assert_eq!(days[0].source, Source::MyQuran);
        // all six times and metadata for day 1
        assert_eq!(days[0], crate::testutil::jakarta_day(1));
        assert_eq!(days[1], crate::testutil::jakarta_day(2));
    }

    #[test]
    fn empty_jadwal_is_unavailable() {
        let http = FakeHttp::with(URL, r#"{"status":true,"data":{"jadwal":[]}}"#);
        assert!(matches!(
            fetch_month(
                &http,
                "https://x",
                "1301",
                2026,
                12,
                chrono_tz::Asia::Jakarta
            ),
            Err(SourceError::Unavailable)
        ));
    }

    #[test]
    fn month_is_zero_padded_in_url() {
        let http = FakeHttp::with(
            "https://x/sholat/jadwal/1301/2027/01",
            include_str!("../../tests/fixtures/myquran_1301_2026_12.json"),
        );
        assert!(
            fetch_month(
                &http,
                "https://x",
                "1301",
                2027,
                1,
                chrono_tz::Asia::Jakarta
            )
            .is_ok()
        );
    }

    #[test]
    fn status_false_is_unavailable() {
        let http = FakeHttp::with(URL, r#"{"status":false,"message":"x"}"#);
        assert!(matches!(
            fetch_month(
                &http,
                "https://x",
                "1301",
                2026,
                12,
                chrono_tz::Asia::Jakarta
            ),
            Err(SourceError::Unavailable)
        ));
    }

    #[test]
    fn dash_time_is_parse_error() {
        let body = include_str!("../../tests/fixtures/myquran_1301_2026_12.json").replacen(
            "\"11:45\"",
            "\"-\"",
            1,
        );
        let http = FakeHttp::with(URL, &body);
        assert!(matches!(
            fetch_month(
                &http,
                "https://x",
                "1301",
                2026,
                12,
                chrono_tz::Asia::Jakarta
            ),
            Err(SourceError::Parse(_))
        ));
    }

    #[test]
    fn http_failure_maps_to_http_error() {
        assert!(matches!(
            fetch_month(
                &FakeHttp::empty(),
                "https://x",
                "1301",
                2026,
                12,
                chrono_tz::Asia::Jakarta
            ),
            Err(SourceError::Http(_))
        ));
    }

    #[test]
    fn out_of_order_times_are_parse_error() {
        let body = include_str!("../../tests/fixtures/myquran_1301_2026_12.json").replacen(
            "\"11:45\"",
            "\"16:45\"",
            1,
        );
        let http = FakeHttp::with(URL, &body);
        assert!(matches!(
            fetch_month(
                &http,
                "https://x",
                "1301",
                2026,
                12,
                chrono_tz::Asia::Jakarta
            ),
            Err(SourceError::Parse(_))
        ));
    }
}
