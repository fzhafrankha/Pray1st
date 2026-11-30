use std::collections::BTreeSet;
use std::path::Path;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};

use crate::model::{DaySchedule, Prayer};
use crate::records::{PrayerKey, Settings, Status, UnlockEvent, merge_status};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("corrupt stored value: {0}")]
    Corrupt(String),
}

const SCHEMA: &str = "
CREATE TABLE schedules (region TEXT NOT NULL, date TEXT NOT NULL, tz TEXT NOT NULL,
  subuh TEXT NOT NULL, terbit TEXT NOT NULL, dzuhur TEXT NOT NULL, ashar TEXT NOT NULL,
  maghrib TEXT NOT NULL, isya TEXT NOT NULL, source TEXT NOT NULL, PRIMARY KEY (region, date));
CREATE TABLE events (date TEXT NOT NULL, prayer TEXT NOT NULL, device_id TEXT NOT NULL,
  kind TEXT NOT NULL, jamak INTEGER NOT NULL, at TEXT NOT NULL, PRIMARY KEY (date, prayer, device_id));
CREATE TABLE records (date TEXT NOT NULL, prayer TEXT NOT NULL, status TEXT NOT NULL,
  PRIMARY KEY (date, prayer));
CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL);
CREATE TABLE allowed_apps (app_id TEXT PRIMARY KEY);
CREATE TABLE location (id INTEGER PRIMARY KEY CHECK (id = 1), lat REAL NOT NULL, lon REAL NOT NULL);
CREATE TABLE outbox (id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, json TEXT NOT NULL);
";

fn enc<T: Serialize>(v: &T) -> Result<String, StoreError> {
    match serde_json::to_value(v)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(StoreError::Corrupt(format!("not a string enum: {other}"))),
    }
}

fn dec<T: DeserializeOwned>(s: &str) -> Result<T, StoreError> {
    serde_json::from_value(serde_json::Value::String(s.to_owned()))
        .map_err(|e| StoreError::Corrupt(format!("{s:?}: {e}")))
}

fn dec_time(s: &str) -> Result<DateTime<Utc>, StoreError> {
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|e| StoreError::Corrupt(format!("{s:?}: {e}")))
}

fn dec_date(s: &str) -> Result<NaiveDate, StoreError> {
    s.parse()
        .map_err(|e| StoreError::Corrupt(format!("{s:?}: {e}")))
}

fn enq(conn: &Connection, kind: &str, json: &str) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO outbox (kind, json) VALUES (?1, ?2)",
        params![kind, json],
    )?;
    Ok(())
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, StoreError> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Store, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store, StoreError> {
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if v < 1 {
            conn.execute_batch(&format!("BEGIN; {SCHEMA} PRAGMA user_version = 1; COMMIT;"))?;
        }
        Ok(Store { conn })
    }

    pub fn put_schedules(&self, region_key: &str, days: &[DaySchedule]) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        for d in days {
            tx.execute(
                "INSERT OR REPLACE INTO schedules VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![
                    region_key,
                    d.date.to_string(),
                    d.tz.name(),
                    d.subuh.to_rfc3339(),
                    d.terbit.to_rfc3339(),
                    d.dzuhur.to_rfc3339(),
                    d.ashar.to_rfc3339(),
                    d.maghrib.to_rfc3339(),
                    d.isya.to_rfc3339(),
                    enc(&d.source)?
                ],
            )?;
        }
        Ok(tx.commit()?)
    }

    pub fn get_schedule(&self, region_key: &str, date: NaiveDate) -> Option<DaySchedule> {
        let row: [String; 9] = self
            .conn
            .query_row(
                "SELECT tz,subuh,terbit,dzuhur,ashar,maghrib,isya,source,date FROM schedules
                 WHERE region=?1 AND date=?2",
                params![region_key, date.to_string()],
                |r| {
                    let mut a: [String; 9] = Default::default();
                    for (i, v) in a.iter_mut().enumerate() {
                        *v = r.get(i)?;
                    }
                    Ok(a)
                },
            )
            .optional()
            .ok()??;
        let t = |i: usize| dec_time(&row[i]).ok();
        Some(DaySchedule {
            date: dec_date(&row[8]).ok()?,
            tz: row[0].parse().ok()?,
            subuh: t(1)?,
            terbit: t(2)?,
            dzuhur: t(3)?,
            ashar: t(4)?,
            maghrib: t(5)?,
            isya: t(6)?,
            source: dec(&row[7]).ok()?,
        })
    }

    pub fn add_event(&self, e: &UnlockEvent) -> Result<bool, StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let n = tx.execute(
            "INSERT OR IGNORE INTO events VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                e.key.date.to_string(),
                enc(&e.key.prayer)?,
                e.device_id,
                enc(&e.kind)?,
                e.jamak,
                e.at.to_rfc3339()
            ],
        )?;
        if n == 0 {
            return Ok(false);
        }
        enq(&tx, "event", &serde_json::to_string(e)?)?;
        tx.commit()?;
        Ok(true)
    }

    pub fn events_between(&self, from: NaiveDate, to: NaiveDate) -> Vec<UnlockEvent> {
        self.try_events_between(from, to).unwrap_or_default()
    }

    fn try_events_between(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<UnlockEvent>, StoreError> {
        let mut st = self.conn.prepare(
            "SELECT date,prayer,device_id,kind,jamak,at FROM events WHERE date BETWEEN ?1 AND ?2",
        )?;
        let rows = st.query_map(params![from.to_string(), to.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, bool>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (d, p, device_id, k, jamak, at) = row?;
            out.push(UnlockEvent {
                key: PrayerKey {
                    date: dec_date(&d)?,
                    prayer: dec(&p)?,
                },
                device_id,
                kind: dec(&k)?,
                jamak,
                at: dec_time(&at)?,
            });
        }
        out.sort_by(|a, b| (a.key, &a.device_id).cmp(&(b.key, &b.device_id)));
        Ok(out)
    }

    pub fn put_record(&self, key: PrayerKey, status: Status) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let (d, p) = (key.date.to_string(), enc(&key.prayer)?);
        let old: Option<String> = tx
            .query_row(
                "SELECT status FROM records WHERE date=?1 AND prayer=?2",
                params![d, p],
                |r| r.get(0),
            )
            .optional()?;
        let best = match old {
            Some(o) => merge_status(dec(&o)?, status),
            None => status,
        };
        tx.execute(
            "INSERT OR REPLACE INTO records VALUES (?1,?2,?3)",
            params![d, p, enc(&best)?],
        )?;
        Ok(tx.commit()?)
    }

    pub fn records_between(&self, from: NaiveDate, to: NaiveDate) -> Vec<(PrayerKey, Status)> {
        self.try_records_between(from, to).unwrap_or_default()
    }

    fn try_records_between(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<(PrayerKey, Status)>, StoreError> {
        let mut st = self
            .conn
            .prepare("SELECT date,prayer,status FROM records WHERE date BETWEEN ?1 AND ?2")?;
        let rows = st.query_map(params![from.to_string(), to.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (d, p, s) = row?;
            out.push((
                PrayerKey {
                    date: dec_date(&d)?,
                    prayer: dec::<Prayer>(&p)?,
                },
                dec(&s)?,
            ));
        }
        out.sort_by_key(|(k, _)| *k);
        Ok(out)
    }

    pub fn settings(&self) -> Option<Settings> {
        let j: String = self
            .conn
            .query_row("SELECT json FROM settings WHERE id=1", [], |r| r.get(0))
            .optional()
            .ok()??;
        serde_json::from_str(&j).ok()
    }

    pub fn put_settings(&self, s: &Settings) -> Result<(), StoreError> {
        let j = serde_json::to_string(s)?;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("INSERT OR REPLACE INTO settings VALUES (1, ?1)", params![j])?;
        enq(&tx, "settings", &j)?;
        Ok(tx.commit()?)
    }

    pub fn allowed_apps(&self) -> BTreeSet<String> {
        let Ok(mut st) = self.conn.prepare("SELECT app_id FROM allowed_apps") else {
            return BTreeSet::new();
        };
        let Ok(rows) = st.query_map([], |r| r.get::<_, String>(0)) else {
            return BTreeSet::new();
        };
        rows.filter_map(Result::ok).collect()
    }

    pub fn set_app_allowed(&self, app_id: &str, allowed: bool) -> Result<(), StoreError> {
        let sql = if allowed {
            "INSERT OR IGNORE INTO allowed_apps VALUES (?1)"
        } else {
            "DELETE FROM allowed_apps WHERE app_id=?1"
        };
        self.conn.execute(sql, params![app_id])?;
        Ok(())
    }

    pub fn last_location(&self) -> Option<(f64, f64)> {
        self.conn
            .query_row("SELECT lat,lon FROM location WHERE id=1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .ok()?
    }

    pub fn set_last_location(&self, lat: f64, lon: f64) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO location VALUES (1, ?1, ?2)",
            params![lat, lon],
        )?;
        Ok(())
    }

    pub fn enqueue_outbox(&self, kind: &str, json: &str) -> Result<(), StoreError> {
        enq(&self.conn, kind, json)
    }

    pub fn pending_outbox(&self, limit: usize) -> Vec<(i64, String, String)> {
        let Ok(mut st) = self
            .conn
            .prepare("SELECT id,kind,json FROM outbox ORDER BY id LIMIT ?1")
        else {
            return Vec::new();
        };
        let Ok(rows) = st.query_map(params![limit as i64], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        }) else {
            return Vec::new();
        };
        rows.filter_map(Result::ok).collect()
    }

    pub fn ack_outbox(&self, ids: &[i64]) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        for id in ids {
            tx.execute("DELETE FROM outbox WHERE id=?1", params![id])?;
        }
        Ok(tx.commit()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Prayer;
    use crate::records::{PrayerKey, ProofKind, Settings, Status, UnlockEvent};
    use crate::testutil::jakarta_day;
    use chrono::{NaiveDate, TimeZone, Utc};

    fn key() -> PrayerKey {
        PrayerKey {
            date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            prayer: Prayer::Subuh,
        }
    }
    fn event() -> UnlockEvent {
        UnlockEvent {
            key: key(),
            device_id: "dev1".into(),
            kind: ProofKind::Button,
            jamak: false,
            at: Utc.with_ymd_and_hms(2026, 12, 1, 5, 0, 0).unwrap(),
        }
    }
    fn settings() -> Settings {
        Settings {
            lead_minutes: [5, 10, 15, 20, 25],
            uzur: true,
            updated_at: Utc.with_ymd_and_hms(2026, 12, 1, 6, 0, 0).unwrap(),
        }
    }

    #[test]
    fn schedule_roundtrip() {
        let s = Store::open_in_memory().unwrap();
        let d = jakarta_day(1);
        s.put_schedules("ID:1301", std::slice::from_ref(&d))
            .unwrap();
        assert_eq!(s.get_schedule("ID:1301", d.date), Some(d));
    }

    #[test]
    fn duplicate_event_ignored() {
        let s = Store::open_in_memory().unwrap();
        assert!(s.add_event(&event()).unwrap());
        assert!(!s.add_event(&event()).unwrap());
        let d = key().date;
        assert_eq!(s.events_between(d, d).len(), 1);
    }

    #[test]
    fn record_merge_keeps_best() {
        let s = Store::open_in_memory().unwrap();
        let d = key().date;
        s.put_record(key(), Status::Terlewat).unwrap();
        s.put_record(key(), Status::TepatWaktu).unwrap();
        assert_eq!(s.records_between(d, d), vec![(key(), Status::TepatWaktu)]);
        s.put_record(key(), Status::Terlewat).unwrap();
        assert_eq!(s.records_between(d, d), vec![(key(), Status::TepatWaktu)]);
    }

    #[test]
    fn events_and_settings_enqueue_outbox() {
        let s = Store::open_in_memory().unwrap();
        s.add_event(&event()).unwrap();
        s.put_settings(&settings()).unwrap();
        let p = s.pending_outbox(10);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].1, "event");
        assert_eq!(p[1].1, "settings");
        let ids: Vec<i64> = p.iter().map(|r| r.0).collect();
        s.ack_outbox(&ids).unwrap();
        assert_eq!(s.pending_outbox(10).len(), 0);
    }

    #[test]
    fn persists_across_reopen() {
        let path = std::env::temp_dir().join(format!("prayer-store-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let s = Store::open(&path).unwrap();
            s.put_settings(&settings()).unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.settings(), Some(settings()));
        drop(s);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn apps_and_location() {
        let s = Store::open_in_memory().unwrap();
        s.set_app_allowed("a", true).unwrap();
        s.set_app_allowed("b", true).unwrap();
        s.set_app_allowed("a", false).unwrap();
        assert_eq!(
            s.allowed_apps().into_iter().collect::<Vec<_>>(),
            vec!["b".to_string()]
        );
        assert_eq!(s.last_location(), None);
        s.set_last_location(-6.2, 106.8).unwrap();
        assert_eq!(s.last_location(), Some((-6.2, 106.8)));
    }
}
