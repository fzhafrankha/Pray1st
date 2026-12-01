//! History / prayer-journal view model (pure, host-testable).
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc, Weekday};
use chrono_tz::Tz;
use prayer_core::store::StoreError;
use prayer_core::{Engine, Prayer, PrayerKey, Status};

use crate::proof::journal_paths;
use crate::view::prayer_name;

pub const NO_HISTORY: &str = "Belum ada riwayat";
/// Shown when the history screen cannot read its data.
pub const LOAD_FAILED: &str = "Gagal memuat riwayat.";

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryCell {
    pub prayer: &'static str,
    pub status: &'static str,
    pub thumb: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryDay {
    pub date: String,
    pub cells: Vec<HistoryCell>,
}

/// Before history started: no record exists and none ever will.
pub const BEFORE_HISTORY: &str = "—";

fn status_text(s: Option<Status>) -> &'static str {
    match s {
        Some(Status::TepatWaktu) => "Tepat waktu",
        Some(Status::Jamak) => "Jamak",
        Some(Status::Uzur) => "Uzur",
        Some(Status::Terlewat) => "Terlewat",
        None => "Belum",
    }
}

/// Where history begins (core `history_start`, R11) and today's lock start per prayer.
#[derive(Debug, Clone, Copy)]
pub struct Origin {
    pub start: DateTime<Utc>,
    pub tz: Tz,
    pub today_lock_start: [DateTime<Utc>; 5],
}

/// "Selasa, 1 Desember 2026".
fn date_text(d: NaiveDate) -> String {
    let day = match d.weekday() {
        Weekday::Mon => "Senin",
        Weekday::Tue => "Selasa",
        Weekday::Wed => "Rabu",
        Weekday::Thu => "Kamis",
        Weekday::Fri => "Jumat",
        Weekday::Sat => "Sabtu",
        Weekday::Sun => "Minggu",
    };
    const MONTHS: [&str; 12] = [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ];
    format!(
        "{day}, {} {} {}",
        d.day(),
        MONTHS[d.month0() as usize],
        d.year()
    )
}

/// Newest day first; up to `days` days ending at `today`, none before the local date of
/// `origin.start`. Five cells per day in prayer order. A prayer without a record shows
/// `BEFORE_HISTORY` when its lock began before history started (any earlier day: never
/// finalized), else "Belum".
pub fn history_rows(
    records: &[(PrayerKey, Status)],
    today: NaiveDate,
    days: u32,
    journal_dir: &Path,
    origin: &Origin,
) -> Vec<HistoryDay> {
    let by_key: HashMap<PrayerKey, Status> = records.iter().copied().collect();
    let first = origin.start.with_timezone(&origin.tz).date_naive();
    (0..i64::from(days))
        .map(|back| today - Duration::days(back))
        .take_while(|&date| date >= first)
        .map(|date| {
            let cells = Prayer::ALL
                .iter()
                .map(|&prayer| {
                    let key = PrayerKey { date, prayer };
                    let thumb = journal_paths(journal_dir, key).1;
                    let missing = if date < today
                        || origin.today_lock_start[prayer as usize] < origin.start
                    {
                        BEFORE_HISTORY
                    } else {
                        status_text(None)
                    };
                    HistoryCell {
                        prayer: prayer_name(prayer),
                        status: by_key
                            .get(&key)
                            .map_or(missing, |&st| status_text(Some(st))),
                        thumb: thumb.is_file().then_some(thumb),
                    }
                })
                .collect();
            HistoryDay {
                date: date_text(date),
                cells,
            }
        })
        .collect()
}

/// Empty when there is no region or history has not started.
pub fn load_history(
    engine: &mut Engine,
    now: DateTime<Utc>,
    days: u32,
    journal_dir: &Path,
) -> Result<Vec<HistoryDay>, String> {
    let snap = engine.snapshot(now).map_err(|e| e.to_string())?;
    let (Some(day), Some(start)) = (
        snap.today,
        engine.store().history_start().map_err(|e| e.to_string())?,
    ) else {
        return Ok(Vec::new());
    };
    let leads = engine.settings().map_err(|e| e.to_string())?.lead_minutes;
    let today = now.with_timezone(&day.tz).date_naive();
    let from = today - Duration::days(i64::from(days.saturating_sub(1)));
    let records = engine
        .store()
        .records_between(from, today)
        .map_err(|e: StoreError| e.to_string())?;
    let origin = Origin {
        start,
        tz: day.tz,
        today_lock_start: Prayer::ALL
            .map(|p| day.time(p) - Duration::minutes(i64::from(leads[p as usize]))),
    };
    Ok(history_rows(&records, today, days, journal_dir, &origin))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::testsupport::{MQ_URL, MYQURAN, jakarta_app, temp_dir};
    use prayer_core::testutil::{FakeHttp, textured_jpeg, wib};

    fn key(d: u32, prayer: Prayer) -> PrayerKey {
        PrayerKey {
            date: NaiveDate::from_ymd_opt(2026, 12, d).unwrap(),
            prayer,
        }
    }

    /// History started at `start`; Jakarta locks 10 minutes before 04:06 / 11:45 / 15:10 /
    /// 17:58 / 19:13 on `today_day`.
    fn origin(start: DateTime<Utc>) -> Origin {
        let mins = [
            4 * 60 + 6,
            11 * 60 + 45,
            15 * 60 + 10,
            17 * 60 + 58,
            19 * 60 + 13,
        ];
        Origin {
            start,
            tz: chrono_tz::Asia::Jakarta,
            today_lock_start: mins.map(|m| wib(1, 0, 0) + Duration::minutes(m - 10)),
        }
    }

    #[test]
    fn history_two_days_newest_first() {
        let dir = temp_dir("history");
        let d1 = key(1, Prayer::Subuh).date;
        let (_, thumb) = journal_paths(&dir, key(1, Prayer::Subuh));
        std::fs::write(&thumb, textured_jpeg()).unwrap();
        let recs = [
            (key(1, Prayer::Subuh), Status::TepatWaktu),
            (key(1, Prayer::Ashar), Status::Terlewat),
            (key(1, Prayer::Maghrib), Status::Jamak),
            (key(1, Prayer::Isya), Status::Uzur),
        ];
        let o = origin(wib(1, 0, 0) - Duration::days(1));
        let rows = history_rows(&recs, d1, 2, &dir, &o);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].date, "Selasa, 1 Desember 2026");
        assert_eq!(rows[1].date, "Senin, 30 November 2026");
        assert_eq!(rows[0].cells[0].status, "Tepat waktu");
        assert_eq!(rows[0].cells[0].thumb.as_deref(), Some(thumb.as_path()));
        assert_eq!(rows[0].cells[1].status, "Belum");
        assert!(rows[0].cells[1].thumb.is_none());
        assert_eq!(rows[0].cells[2].status, "Terlewat");
        assert_eq!(rows[0].cells[2].prayer, "Ashar");
        assert_eq!(rows[0].cells[3].status, "Jamak");
        assert_eq!(rows[0].cells[4].status, "Uzur");
        // Yesterday had no record and history already ran: never finalized.
        assert_eq!(rows[1].cells[0].status, "—");
    }

    #[test]
    fn days_before_history_start_are_omitted() {
        let dir = temp_dir("history-omit");
        let rows = history_rows(
            &[],
            key(1, Prayer::Subuh).date,
            30,
            &dir,
            &origin(wib(1, 9, 0)),
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date, "Selasa, 1 Desember 2026");
    }

    #[test]
    fn before_start_cells_dash_future_cells_belum() {
        let dir = temp_dir("history-dash");
        let d = key(1, Prayer::Subuh).date;
        let rows = history_rows(&[], d, 1, &dir, &origin(wib(1, 12, 0)));
        let st: Vec<_> = rows[0].cells.iter().map(|c| c.status).collect();
        assert_eq!(st, ["—", "—", "Belum", "Belum", "Belum"]);
        // Lock already started but history began inside the window: still counted.
        let rows = history_rows(&[], d, 1, &dir, &origin(wib(1, 11, 30)));
        assert_eq!(rows[0].cells[1].status, "Belum");
    }

    #[test]
    fn load_history_mid_day_start_and_no_history() {
        let dir = temp_dir("history-load");
        let a = App::new(
            &dir,
            "phone",
            Box::new(FakeHttp::with(MQ_URL, MYQURAN)),
            wib(1, 0, 0),
        )
        .unwrap();
        // Region but no location fix yet: no history.
        assert!(
            load_history(&mut a.engine(), wib(1, 9, 0), 3, &dir)
                .unwrap()
                .is_empty()
        );
        a.engine()
            .set_location(-6.2088, 106.8456, wib(1, 12, 0))
            .unwrap();
        let rows = load_history(&mut a.engine(), wib(1, 12, 5), 3, &dir).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date, "Selasa, 1 Desember 2026");
        let st: Vec<_> = rows[0].cells.iter().map(|c| c.status).collect();
        assert_eq!(st, ["—", "—", "Belum", "Belum", "Belum"]);
        let b = jakarta_app(&temp_dir("history-b"));
        let rows = load_history(&mut b.engine(), wib(1, 9, 0), 3, &dir).unwrap();
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn strings() {
        assert_eq!(NO_HISTORY, "Belum ada riwayat");
        assert_eq!(LOAD_FAILED, "Gagal memuat riwayat.");
        assert_eq!(BEFORE_HISTORY, "—");
    }
}
