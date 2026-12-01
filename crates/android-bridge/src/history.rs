//! History / prayer-journal view model (pure, host-testable).
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc, Weekday};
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

fn status_text(s: Option<Status>) -> &'static str {
    match s {
        Some(Status::TepatWaktu) => "Tepat waktu",
        Some(Status::Jamak) => "Jamak",
        Some(Status::Uzur) => "Uzur",
        Some(Status::Terlewat) => "Terlewat",
        None => "Belum",
    }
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

/// Newest day first; `days` days ending at `today`, five cells per day in prayer order.
pub fn history_rows(
    records: &[(PrayerKey, Status)],
    today: NaiveDate,
    days: u32,
    journal_dir: &Path,
) -> Vec<HistoryDay> {
    let by_key: HashMap<PrayerKey, Status> = records.iter().copied().collect();
    (0..i64::from(days))
        .map(|back| {
            let date = today - Duration::days(back);
            let cells = Prayer::ALL
                .iter()
                .map(|&prayer| {
                    let key = PrayerKey { date, prayer };
                    let thumb = journal_paths(journal_dir, key).1;
                    HistoryCell {
                        prayer: prayer_name(prayer),
                        status: status_text(by_key.get(&key).copied()),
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

/// Empty when there is no region yet (no schedule, hence no local date).
pub fn load_history(
    engine: &mut Engine,
    now: DateTime<Utc>,
    days: u32,
    journal_dir: &Path,
) -> Result<Vec<HistoryDay>, String> {
    let snap = engine.snapshot(now).map_err(|e| e.to_string())?;
    let Some(day) = snap.today else {
        return Ok(Vec::new());
    };
    let today = now.with_timezone(&day.tz).date_naive();
    let from = today - Duration::days(i64::from(days.saturating_sub(1)));
    let records = engine
        .store()
        .records_between(from, today)
        .map_err(|e: StoreError| e.to_string())?;
    Ok(history_rows(&records, today, days, journal_dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::{jakarta_app, temp_dir};
    use prayer_core::testutil::{textured_jpeg, wib};

    #[test]
    fn history_two_days_newest_first() {
        let dir = temp_dir("history");
        let d1 = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let subuh = PrayerKey {
            date: d1,
            prayer: Prayer::Subuh,
        };
        let (_, thumb) = journal_paths(&dir, subuh);
        std::fs::write(&thumb, textured_jpeg()).unwrap();
        let recs = [
            (subuh, Status::TepatWaktu),
            (
                PrayerKey {
                    date: d1,
                    prayer: Prayer::Ashar,
                },
                Status::Terlewat,
            ),
        ];
        let rows = history_rows(&recs, d1, 2, &dir);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].date, "Selasa, 1 Desember 2026");
        assert_eq!(rows[1].date, "Senin, 30 November 2026");
        assert_eq!(rows[0].cells[0].status, "Tepat waktu");
        assert_eq!(rows[0].cells[0].thumb.as_deref(), Some(thumb.as_path()));
        assert_eq!(rows[0].cells[1].status, "Belum");
        assert!(rows[0].cells[1].thumb.is_none());
        assert_eq!(rows[0].cells[2].status, "Terlewat");
        assert_eq!(rows[0].cells[2].prayer, "Ashar");
    }

    #[test]
    fn load_history_uses_region_date_and_empty_without_region() {
        let dir = temp_dir("history-load");
        let a = jakarta_app(&dir);
        let rows = load_history(&mut a.engine(), wib(1, 9, 0), 3, &dir).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].date, "Selasa, 1 Desember 2026");
        let fresh = crate::app::App::new(
            &temp_dir("history-fresh"),
            "phone",
            Box::new(prayer_core::testutil::FakeHttp::with("x", "y")),
            wib(1, 0, 0),
        )
        .unwrap();
        assert!(
            load_history(&mut fresh.engine(), wib(1, 9, 0), 3, &dir)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn strings() {
        assert_eq!(NO_HISTORY, "Belum ada riwayat");
        assert_eq!(LOAD_FAILED, "Gagal memuat riwayat.");
    }
}
