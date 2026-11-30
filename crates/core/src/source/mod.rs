pub mod aladhan;
pub mod myquran;
pub mod offline;

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

use crate::model::DaySchedule;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SourceError {
    #[error("http: {0}")]
    Http(String),
    #[error("parse: {0}")]
    Parse(String),
    #[error("source unavailable")]
    Unavailable,
}

impl From<crate::http::HttpError> for SourceError {
    fn from(e: crate::http::HttpError) -> Self {
        SourceError::Http(e.0)
    }
}

/// Rejects a day whose times are not strictly subuh < terbit < dzuhur < ashar < maghrib < isya.
/// An Isya before noon that precedes Maghrib is past local midnight (high latitudes): next day.
pub(crate) fn chronological(mut d: DaySchedule) -> Result<DaySchedule, SourceError> {
    if d.isya <= d.maghrib && d.isya.with_timezone(&d.tz).hour() < 12 {
        d.isya += Duration::days(1);
    }
    let v = [d.subuh, d.terbit, d.dzuhur, d.ashar, d.maghrib, d.isya];
    if v.windows(2).all(|p| p[0] < p[1]) {
        Ok(d)
    } else {
        Err(SourceError::Parse(format!(
            "times out of order on {}",
            d.date
        )))
    }
}

/// Local "HH:MM" on `date` in `tz` -> UTC. An ambiguous time (DST overlap) takes the earlier
/// instant; a nonexistent one (DST gap) is a parse error.
pub(crate) fn local_to_utc(
    tz: Tz,
    date: NaiveDate,
    hhmm: &str,
) -> Result<DateTime<Utc>, SourceError> {
    let time = NaiveTime::parse_from_str(hhmm.trim(), "%H:%M")
        .map_err(|e| SourceError::Parse(format!("bad time {hhmm:?}: {e}")))?;
    tz.from_local_datetime(&date.and_time(time))
        .earliest()
        .map(|d| d.with_timezone(&Utc))
        .ok_or_else(|| SourceError::Parse(format!("nonexistent local time {hhmm} on {date}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dst_gap_is_parse_error() {
        let d = NaiveDate::from_ymd_opt(2026, 3, 8).unwrap();
        assert!(matches!(
            local_to_utc(chrono_tz::America::New_York, d, "02:30"),
            Err(SourceError::Parse(_))
        ));
    }

    #[test]
    fn dst_overlap_takes_earliest() {
        // 01:30 happens twice; the first one is EDT (UTC-4) = 05:30 UTC.
        let d = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
        assert_eq!(
            local_to_utc(chrono_tz::America::New_York, d, "01:30").unwrap(),
            Utc.with_ymd_and_hms(2026, 11, 1, 5, 30, 0).unwrap()
        );
    }

    #[test]
    fn dash_is_parse_error() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert!(matches!(
            local_to_utc(chrono_tz::Asia::Jakarta, d, "-"),
            Err(SourceError::Parse(_))
        ));
    }
}
