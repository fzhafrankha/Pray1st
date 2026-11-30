pub mod aladhan;
pub mod myquran;

use chrono::{DateTime, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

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

/// Local "HH:MM" on `date` in `tz` -> UTC. Ambiguous/nonexistent local time is a parse error.
pub(crate) fn local_to_utc(
    tz: Tz,
    date: NaiveDate,
    hhmm: &str,
) -> Result<DateTime<Utc>, SourceError> {
    let time = NaiveTime::parse_from_str(hhmm.trim(), "%H:%M")
        .map_err(|e| SourceError::Parse(format!("bad time {hhmm:?}: {e}")))?;
    tz.from_local_datetime(&date.and_time(time))
        .single()
        .map(|d| d.with_timezone(&Utc))
        .ok_or_else(|| SourceError::Parse(format!("ambiguous local time {hhmm} on {date}")))
}
