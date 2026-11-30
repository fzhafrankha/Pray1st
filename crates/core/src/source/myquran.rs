use chrono::NaiveDate;
use chrono_tz::Tz;
use serde::Deserialize;

use super::{SourceError, local_to_utc};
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
    data.jadwal
        .iter()
        .map(|d| {
            let date = NaiveDate::parse_from_str(&d.date, "%Y-%m-%d")
                .map_err(|e| SourceError::Parse(format!("bad date {:?}: {e}", d.date)))?;
            Ok(DaySchedule {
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
        .collect()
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
}
