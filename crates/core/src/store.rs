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

const SCHEMA_V2: &str = "
CREATE TABLE history_start (id INTEGER PRIMARY KEY CHECK (id = 1), at TEXT NOT NULL);
";

/// When the proof was given (records written before v3 keep NULL: no time shown).
const SCHEMA_V3: &str = "
ALTER TABLE records ADD COLUMN proof_at TEXT;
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

/// A record with its proof time (`None`: no proof, or written before schema v3).
pub type RecordRow = (PrayerKey, Status, Option<DateTime<Utc>>);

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
        if v < 2 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V2} PRAGMA user_version = 2; COMMIT;"
            ))?;
        }
        if v < 3 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V3} PRAGMA user_version = 3; COMMIT;"
            ))?;
        }
        Ok(Store { conn })
    }

    #[cfg(test)]
    pub(crate) fn exec_raw(&self, sql: &str) {
        self.conn.execute_batch(sql).unwrap();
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

    pub fn get_schedule(
        &self,
        region_key: &str,
        date: NaiveDate,
    ) -> Result<Option<DaySchedule>, StoreError> {
        let row: Option<[String; 9]> = self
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
            .optional()?;
        let Some(row) = row else { return Ok(None) };
        let t = |i: usize| dec_time(&row[i]);
        Ok(Some(DaySchedule {
            date: dec_date(&row[8])?,
            tz: row[0]
                .parse()
                .map_err(|e| StoreError::Corrupt(format!("{:?}: {e}", row[0])))?,
            subuh: t(1)?,
            terbit: t(2)?,
            dzuhur: t(3)?,
            ashar: t(4)?,
            maghrib: t(5)?,
            isya: t(6)?,
            source: dec(&row[7])?,
        }))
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

    pub fn events_between(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<UnlockEvent>, StoreError> {
        self.try_events_between(from, to)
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
        self.put_record_at(key, status, None)
    }

    /// Like [`Store::put_record`], with the proof time (`None`: no proof). The time follows the
    /// status that wins the merge; a kept status keeps its own time unless it had none.
    pub fn put_record_at(
        &self,
        key: PrayerKey,
        status: Status,
        proof_at: Option<DateTime<Utc>>,
    ) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let (d, p) = (key.date.to_string(), enc(&key.prayer)?);
        let old: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT status, proof_at FROM records WHERE date=?1 AND prayer=?2",
                params![d, p],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (best, at) = match old {
            Some((o, old_at)) => {
                let o: Status = dec(&o)?;
                let old_at = old_at.as_deref().map(dec_time).transpose()?;
                let best = merge_status(o, status);
                (
                    best,
                    if best == o {
                        old_at.or(proof_at)
                    } else {
                        proof_at.or(old_at)
                    },
                )
            }
            None => (status, proof_at),
        };
        tx.execute(
            "INSERT OR REPLACE INTO records (date, prayer, status, proof_at) VALUES (?1,?2,?3,?4)",
            params![d, p, enc(&best)?, at.map(|t| t.to_rfc3339())],
        )?;
        Ok(tx.commit()?)
    }

    pub fn records_between(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<(PrayerKey, Status)>, StoreError> {
        Ok(self
            .records_with_time_between(from, to)?
            .into_iter()
            .map(|(k, s, _)| (k, s))
            .collect())
    }

    /// Records with their proof time (`None` for no proof, or a record written before v3).
    pub fn records_with_time_between(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<RecordRow>, StoreError> {
        let mut st = self.conn.prepare(
            "SELECT date,prayer,status,proof_at FROM records WHERE date BETWEEN ?1 AND ?2",
        )?;
        let rows = st.query_map(params![from.to_string(), to.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (d, p, s, at) = row?;
            out.push((
                PrayerKey {
                    date: dec_date(&d)?,
                    prayer: dec::<Prayer>(&p)?,
                },
                dec(&s)?,
                at.as_deref().map(dec_time).transpose()?,
            ));
        }
        out.sort_by_key(|(k, _, _)| *k);
        Ok(out)
    }

    pub fn settings(&self) -> Result<Option<Settings>, StoreError> {
        let j: Option<String> = self
            .conn
            .query_row("SELECT json FROM settings WHERE id=1", [], |r| r.get(0))
            .optional()?;
        j.map(|j| {
            serde_json::from_str(&j).map_err(|e| StoreError::Corrupt(format!("settings: {e}")))
        })
        .transpose()
    }

    pub fn put_settings(&self, s: &Settings) -> Result<(), StoreError> {
        let j = serde_json::to_string(s)?;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("INSERT OR REPLACE INTO settings VALUES (1, ?1)", params![j])?;
        enq(&tx, "settings", &j)?;
        Ok(tx.commit()?)
    }

    pub fn allowed_apps(&self) -> Result<BTreeSet<String>, StoreError> {
        let mut st = self.conn.prepare("SELECT app_id FROM allowed_apps")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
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

    pub fn last_location(&self) -> Result<Option<(f64, f64)>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT lat,lon FROM location WHERE id=1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?)
    }

    pub fn set_last_location(&self, lat: f64, lon: f64) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO location VALUES (1, ?1, ?2)",
            params![lat, lon],
        )?;
        Ok(())
    }

    /// First moment history is tracked; windows before it are never finalized.
    pub fn history_start(&self) -> Result<Option<DateTime<Utc>>, StoreError> {
        let at: Option<String> = self
            .conn
            .query_row("SELECT at FROM history_start WHERE id=1", [], |r| r.get(0))
            .optional()?;
        at.as_deref().map(dec_time).transpose()
    }

    pub fn set_history_start(&self, t: DateTime<Utc>) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO history_start VALUES (1, ?1)",
            params![t.to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn enqueue_outbox(&self, kind: &str, json: &str) -> Result<(), StoreError> {
        enq(&self.conn, kind, json)
    }

    pub fn pending_outbox(&self, limit: usize) -> Result<Vec<(i64, String, String)>, StoreError> {
        let mut st = self
            .conn
            .prepare("SELECT id,kind,json FROM outbox ORDER BY id LIMIT ?1")?;
        let rows = st.query_map(params![limit as i64], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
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
            language: crate::records::Language::English,
            updated_at: Utc.with_ymd_and_hms(2026, 12, 1, 6, 0, 0).unwrap(),
        }
    }

    #[test]
    fn schedule_roundtrip() {
        let s = Store::open_in_memory().unwrap();
        let d = jakarta_day(1);
        s.put_schedules("ID:1301", std::slice::from_ref(&d))
            .unwrap();
        assert_eq!(s.get_schedule("ID:1301", d.date).unwrap(), Some(d));
    }

    #[test]
    fn duplicate_event_ignored() {
        let s = Store::open_in_memory().unwrap();
        assert!(s.add_event(&event()).unwrap());
        assert!(!s.add_event(&event()).unwrap());
        let d = key().date;
        assert_eq!(s.events_between(d, d).unwrap().len(), 1);
    }

    #[test]
    fn record_merge_keeps_best() {
        let s = Store::open_in_memory().unwrap();
        let d = key().date;
        s.put_record(key(), Status::Terlewat).unwrap();
        s.put_record(key(), Status::TepatWaktu).unwrap();
        assert_eq!(
            s.records_between(d, d).unwrap(),
            vec![(key(), Status::TepatWaktu)]
        );
        s.put_record(key(), Status::Terlewat).unwrap();
        assert_eq!(
            s.records_between(d, d).unwrap(),
            vec![(key(), Status::TepatWaktu)]
        );
    }

    #[test]
    fn events_and_settings_enqueue_outbox() {
        let s = Store::open_in_memory().unwrap();
        s.add_event(&event()).unwrap();
        s.put_settings(&settings()).unwrap();
        let p = s.pending_outbox(10).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].1, "event");
        assert_eq!(p[1].1, "settings");
        let ids: Vec<i64> = p.iter().map(|r| r.0).collect();
        s.ack_outbox(&ids).unwrap();
        assert_eq!(s.pending_outbox(10).unwrap().len(), 0);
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
        assert_eq!(s.settings().unwrap(), Some(settings()));
        drop(s);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn history_start_roundtrip_and_v1_migration() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(&format!("{SCHEMA} PRAGMA user_version = 1;"))
            .unwrap();
        let s = Store::init(conn).unwrap();
        assert_eq!(s.history_start().unwrap(), None);
        let t = DateTime::<Utc>::UNIX_EPOCH + chrono::Duration::hours(5);
        s.set_history_start(t).unwrap();
        assert_eq!(s.history_start().unwrap(), Some(t));
    }

    #[test]
    fn v2_records_migrate_without_time() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(&format!(
            "{SCHEMA} {SCHEMA_V2} PRAGMA user_version = 2;
             INSERT INTO records VALUES ('2026-12-01','Subuh','TepatWaktu');"
        ))
        .unwrap();
        let s = Store::init(conn).unwrap();
        let d = key().date;
        assert_eq!(
            s.records_with_time_between(d, d).unwrap(),
            vec![(key(), Status::TepatWaktu, None)]
        );
        // Reopening an up-to-date store changes nothing.
        let v: i64 = s
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 3);
        // A merge into an old row without time takes the new time.
        let t = Utc.with_ymd_and_hms(2026, 11, 30, 21, 10, 0).unwrap();
        s.put_record_at(key(), Status::TepatWaktu, Some(t)).unwrap();
        assert_eq!(s.records_with_time_between(d, d).unwrap()[0].2, Some(t));
    }

    #[test]
    fn record_time_follows_the_winning_status() {
        let s = Store::open_in_memory().unwrap();
        let d = key().date;
        let t1 = Utc.with_ymd_and_hms(2026, 11, 30, 21, 10, 0).unwrap();
        let t2 = t1 + chrono::Duration::minutes(5);
        s.put_record_at(key(), Status::Jamak, Some(t1)).unwrap();
        s.put_record_at(key(), Status::TepatWaktu, Some(t2))
            .unwrap();
        assert_eq!(
            s.records_with_time_between(d, d).unwrap(),
            vec![(key(), Status::TepatWaktu, Some(t2))]
        );
        // A losing status never replaces the time.
        s.put_record_at(key(), Status::Terlewat, None).unwrap();
        s.put_record_at(key(), Status::Jamak, Some(t1)).unwrap();
        assert_eq!(
            s.records_with_time_between(d, d).unwrap(),
            vec![(key(), Status::TepatWaktu, Some(t2))]
        );
        assert_eq!(
            s.records_between(d, d).unwrap(),
            vec![(key(), Status::TepatWaktu)]
        );
    }

    #[test]
    fn apps_and_location() {
        let s = Store::open_in_memory().unwrap();
        s.set_app_allowed("a", true).unwrap();
        s.set_app_allowed("b", true).unwrap();
        s.set_app_allowed("a", false).unwrap();
        assert_eq!(
            s.allowed_apps().unwrap().into_iter().collect::<Vec<_>>(),
            vec!["b".to_string()]
        );
        assert_eq!(s.last_location().unwrap(), None);
        s.set_last_location(-6.2, 106.8).unwrap();
        assert_eq!(s.last_location().unwrap(), Some((-6.2, 106.8)));
    }

    #[test]
    fn settings_without_language_read_as_system() {
        let s = Store::open_in_memory().unwrap();
        s.conn
            .execute(
                "INSERT INTO settings VALUES (1, '{\"lead_minutes\":[1,2,3,4,5],\"uzur\":false,\"updated_at\":\"2026-12-01T06:00:00Z\"}')",
                [],
            )
            .unwrap();
        let got = s.settings().unwrap().unwrap();
        assert_eq!(got.language, crate::records::Language::System);
        assert_eq!(got.lead_minutes, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn corrupt_rows_fail_loud() {
        let s = Store::open_in_memory().unwrap();
        s.conn
            .execute("INSERT INTO settings VALUES (1, 'not json')", [])
            .unwrap();
        assert!(matches!(s.settings(), Err(StoreError::Corrupt(_))));
        s.conn
            .execute(
                "INSERT INTO events VALUES ('2026-12-01','Subuh','d','Button',0,'garbage')",
                [],
            )
            .unwrap();
        let d = key().date;
        assert!(matches!(
            s.events_between(d, d),
            Err(StoreError::Corrupt(_))
        ));
    }
}
