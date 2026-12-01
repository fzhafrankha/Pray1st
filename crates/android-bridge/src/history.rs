//! History / prayer-journal view model (pure, host-testable).
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc, Weekday};
use chrono_tz::Tz;
use prayer_core::store::StoreError;
use prayer_core::{Engine, Prayer, PrayerKey, Status};

use crate::i18n::{K, Loc};
use crate::proof::journal_paths;

/// What a History cell shows: the badge shape and colour are chosen from this, never from text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKind {
    OnTime,
    Jamak,
    Uzur,
    Missed,
    NotYet,
    /// Before history started: no record exists and none ever will.
    Before,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryCell {
    pub prayer: &'static str,
    pub status: &'static str,
    pub kind: CellKind,
    /// Screen-reader label: "Dzuhur, Senin, 30 November 2026: Tepat waktu, ada foto".
    pub label: String,
    pub thumb: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryDay {
    pub date: String,
    pub cells: Vec<HistoryCell>,
}

/// Before history started: no record exists and none ever will.
pub const BEFORE_HISTORY: &str = "—";

fn kind(s: Option<Status>) -> CellKind {
    match s {
        Some(Status::TepatWaktu) => CellKind::OnTime,
        Some(Status::Jamak) => CellKind::Jamak,
        Some(Status::Uzur) => CellKind::Uzur,
        Some(Status::Terlewat) => CellKind::Missed,
        None => CellKind::NotYet,
    }
}

fn status_text(k: CellKind, loc: Loc) -> &'static str {
    match k {
        CellKind::Before => BEFORE_HISTORY,
        k => loc.t(match k {
            CellKind::OnTime => K::OnTime,
            CellKind::Jamak => K::Jamak,
            CellKind::Uzur => K::Uzur,
            CellKind::Missed => K::Missed,
            _ => K::NotYet,
        }),
    }
}

/// Catalog key of a record status ("Tepat waktu", "Jamak", "Uzur", "Terlewat").
pub fn status_key(st: Status) -> K {
    match st {
        Status::TepatWaktu => K::OnTime,
        Status::Jamak => K::Jamak,
        Status::Uzur => K::Uzur,
        Status::Terlewat => K::Missed,
    }
}

/// Where history begins (core `history_start`, R11) and today's lock start per prayer.
#[derive(Debug, Clone, Copy)]
pub struct Origin {
    pub start: DateTime<Utc>,
    pub tz: Tz,
    pub today_lock_start: [DateTime<Utc>; 5],
}

/// "Selasa, 1 Desember 2026" / "Tuesday, 1 December 2026".
pub fn date_text(d: NaiveDate, loc: Loc) -> String {
    let day = loc.t(match d.weekday() {
        Weekday::Mon => K::Monday,
        Weekday::Tue => K::Tuesday,
        Weekday::Wed => K::Wednesday,
        Weekday::Thu => K::Thursday,
        Weekday::Fri => K::Friday,
        Weekday::Sat => K::Saturday,
        Weekday::Sun => K::Sunday,
    });
    const MONTHS: [K; 12] = [
        K::January,
        K::February,
        K::March,
        K::April,
        K::May,
        K::June,
        K::July,
        K::August,
        K::September,
        K::October,
        K::November,
        K::December,
    ];
    format!(
        "{day}, {} {} {}",
        d.day(),
        loc.t(MONTHS[d.month0() as usize]),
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
    loc: Loc,
) -> Vec<HistoryDay> {
    let by_key: HashMap<PrayerKey, Status> = records.iter().copied().collect();
    let first = origin.start.with_timezone(&origin.tz).date_naive();
    (0..i64::from(days))
        .map(|back| today - Duration::days(back))
        .take_while(|&date| date >= first)
        .map(|date| {
            let date_text = date_text(date, loc);
            let cells = Prayer::ALL
                .iter()
                .map(|&prayer| {
                    let key = PrayerKey { date, prayer };
                    let thumb = journal_paths(journal_dir, key).1;
                    let missing = if date < today
                        || origin.today_lock_start[prayer as usize] < origin.start
                    {
                        CellKind::Before
                    } else {
                        CellKind::NotYet
                    };
                    let kind = by_key.get(&key).map_or(missing, |&st| kind(Some(st)));
                    let thumb = thumb.is_file().then_some(thumb);
                    let name = loc.prayer(prayer);
                    let said = match kind {
                        CellKind::Before => loc.t(K::NotRecorded),
                        k => status_text(k, loc),
                    };
                    let mut label = format!("{name}, {date_text}: {said}");
                    if thumb.is_some() {
                        label = format!("{label}, {}", loc.t(K::WithPhoto));
                    }
                    HistoryCell {
                        prayer: name,
                        status: status_text(kind, loc),
                        kind,
                        label,
                        thumb,
                    }
                })
                .collect();
            HistoryDay {
                date: date_text,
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
    loc: Loc,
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
    Ok(history_rows(
        &records,
        today,
        days,
        journal_dir,
        &origin,
        loc,
    ))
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
        let rows = history_rows(&recs, d1, 2, &dir, &o, Loc::ID);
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
        let en = history_rows(&recs, d1, 2, &dir, &o, Loc::EN);
        assert_eq!(en[0].date, "Tuesday, 1 December 2026");
        assert_eq!(en[1].date, "Monday, 30 November 2026");
        let st: Vec<_> = en[0].cells.iter().map(|c| (c.prayer, c.status)).collect();
        assert_eq!(
            st,
            [
                ("Fajr", "On time"),
                ("Dhuhr", "Not yet"),
                ("Asr", "Missed"),
                ("Maghrib", "Jamak"),
                ("Isha", "Uzur")
            ]
        );
        assert_eq!(en[1].cells[0].status, "—");
        let kinds: Vec<_> = rows[0].cells.iter().map(|c| c.kind).collect();
        use CellKind::*;
        assert_eq!(kinds, [OnTime, NotYet, Missed, Jamak, Uzur]);
        assert_eq!(rows[1].cells[0].kind, Before);
        assert_eq!(
            rows[0].cells[0].label,
            "Subuh, Selasa, 1 Desember 2026: Tepat waktu, ada foto"
        );
        assert_eq!(
            rows[1].cells[0].label,
            "Subuh, Senin, 30 November 2026: tidak tercatat"
        );
        assert_eq!(
            en[0].cells[2].label,
            "Asr, Tuesday, 1 December 2026: Missed"
        );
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
            Loc::ID,
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date, "Selasa, 1 Desember 2026");
    }

    #[test]
    fn before_start_cells_dash_future_cells_belum() {
        let dir = temp_dir("history-dash");
        let d = key(1, Prayer::Subuh).date;
        let rows = history_rows(&[], d, 1, &dir, &origin(wib(1, 12, 0)), Loc::ID);
        let st: Vec<_> = rows[0].cells.iter().map(|c| c.status).collect();
        assert_eq!(st, ["—", "—", "Belum", "Belum", "Belum"]);
        // Lock already started but history began inside the window: still counted.
        let rows = history_rows(&[], d, 1, &dir, &origin(wib(1, 11, 30)), Loc::ID);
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
            load_history(&mut a.engine(), wib(1, 9, 0), 3, &dir, Loc::ID)
                .unwrap()
                .is_empty()
        );
        a.engine()
            .set_location(-6.2088, 106.8456, wib(1, 12, 0))
            .unwrap();
        let rows = load_history(&mut a.engine(), wib(1, 12, 5), 3, &dir, Loc::ID).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date, "Selasa, 1 Desember 2026");
        let st: Vec<_> = rows[0].cells.iter().map(|c| c.status).collect();
        assert_eq!(st, ["—", "—", "Belum", "Belum", "Belum"]);
        let b = jakarta_app(&temp_dir("history-b"));
        let rows = load_history(&mut b.engine(), wib(1, 9, 0), 3, &dir, Loc::ID).unwrap();
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn strings() {
        assert_eq!(Loc::ID.t(K::NoHistory), "Belum ada riwayat");
        assert_eq!(Loc::EN.t(K::NoHistory), "No history yet");
        assert_eq!(Loc::ID.t(K::HistoryLoadFailed), "Gagal memuat riwayat.");
        assert_eq!(
            Loc::EN.t(K::HistoryLoadFailed),
            "Could not load the history."
        );
        assert_eq!(BEFORE_HISTORY, "—");
        assert_eq!(
            Loc::ID.t(K::HistoryEmptyBody),
            "Riwayat terisi setelah waktu sholat pertama lewat."
        );
        assert_eq!(
            Loc::EN.t(K::HistoryEmptyBody),
            "History fills in once the first prayer time has passed."
        );
    }
}
