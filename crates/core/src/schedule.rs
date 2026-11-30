//! Schedule service: myquran (Indonesia) -> Aladhan -> offline calculation, cached per month in the Store.
use chrono::{Datelike, NaiveDate};

use crate::config::Config;
use crate::http::HttpGet;
use crate::model::{DaySchedule, Source};
use crate::region::Region;
use crate::source::{aladhan, myquran, offline};
use crate::store::{Store, StoreError};

pub struct ScheduleService<'a> {
    pub cfg: &'a Config,
    pub http: &'a dyn HttpGet,
    pub store: &'a Store,
}

fn month_dates(year: i32, month: u32) -> Vec<NaiveDate> {
    (1..=31)
        .map_while(|d| NaiveDate::from_ymd_opt(year, month, d))
        .collect()
}

impl ScheduleService<'_> {
    /// Cache read; a corrupt row counts as a miss so it gets refetched and overwritten.
    fn cached(&self, region: &Region, date: NaiveDate) -> Result<Option<DaySchedule>, StoreError> {
        match self.store.get_schedule(&region.key(), date) {
            Err(StoreError::Corrupt(_)) => Ok(None),
            other => other,
        }
    }

    fn fetch_online(&self, region: &Region, year: i32, month: u32) -> Vec<DaySchedule> {
        let s = &self.cfg.schedule;
        let mut days = region
            .kabkota
            .as_ref()
            .and_then(|k| {
                myquran::fetch_month(self.http, &s.myquran_base, &k.id, year, month, k.tz).ok()
            })
            .or_else(|| {
                let id = self.cfg.method_for(&region.country).aladhan_id;
                aladhan::fetch_month(
                    self.http,
                    &s.aladhan_base,
                    region.lat,
                    region.lon,
                    id,
                    year,
                    month,
                )
                .ok()
            })
            .unwrap_or_default();
        days.retain(|d| d.date.year() == year && d.date.month() == month);
        days
    }

    /// Fills the month into the cache. Skips when every day is cached and none is `Offline`.
    /// Never fails on network/source errors: missing days are computed offline, and a day the
    /// offline calculation rejects (non-finite location only, R14) is skipped, not the month.
    /// A `month` outside 1..=12 (or an unrepresentable year) is a no-op returning `Offline`.
    pub fn ensure_month(
        &self,
        region: &Region,
        year: i32,
        month: u32,
    ) -> Result<Source, StoreError> {
        let dates = month_dates(year, month);
        if dates.is_empty() {
            return Ok(Source::Offline);
        }
        let mut existing = Vec::new();
        for &d in &dates {
            existing.push(self.cached(region, d)?);
        }
        if existing
            .iter()
            .all(|e| e.as_ref().is_some_and(|e| e.source != Source::Offline))
        {
            return Ok(existing[0].as_ref().map_or(Source::Offline, |e| e.source));
        }

        let online = self.fetch_online(region, year, month);
        let source = online.first().map_or(Source::Offline, |d| d.source);
        let spec = self.cfg.method_for(&region.country);
        let mut out = online;
        // Keep existing cached days (never downgrade online -> offline on a failed retry).
        for (d, old) in dates.iter().zip(existing) {
            if out.iter().any(|o| o.date == *d) {
                continue;
            }
            if old.is_none()
                && let Ok(day) = offline::compute_day(*d, region.lat, region.lon, region.tz, spec)
            {
                out.push(day);
            }
        }
        self.store.put_schedules(&region.key(), &out)?;
        Ok(source)
    }

    pub fn day(&self, region: &Region, date: NaiveDate) -> Result<DaySchedule, StoreError> {
        if let Some(d) = self.cached(region, date)? {
            return Ok(d);
        }
        self.ensure_month(region, date.year(), date.month())?;
        self.cached(region, date)?
            .ok_or_else(|| StoreError::Corrupt(format!("no schedule for {date}")))
    }

    /// Current month plus `months_ahead` following months.
    pub fn refresh(&self, region: &Region, today: NaiveDate) -> Result<(), StoreError> {
        let (mut y, mut m) = (today.year(), today.month());
        for _ in 0..=self.cfg.schedule.months_ahead {
            self.ensure_month(region, y, m)?;
            (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::KabKota;
    use crate::testutil::FakeHttp;
    use chrono::{TimeZone, Utc};

    const MYQURAN: &str = include_str!("../tests/fixtures/myquran_1301_2026_12.json");
    const ALADHAN: &str = include_str!("../tests/fixtures/aladhan_makkah_2026_12.json");
    const MQ_URL: &str = "https://api.myquran.com/v2/sholat/jadwal/1301/2026/12";
    const MQ_JAN_URL: &str = "https://api.myquran.com/v2/sholat/jadwal/1301/2027/01";
    const AL_MAKKAH_URL: &str =
        "https://api.aladhan.com/v1/calendar/2026/12?latitude=21.4225&longitude=39.8262&method=4";
    const AL_JAKARTA_URL: &str =
        "https://api.aladhan.com/v1/calendar/2026/12?latitude=-6.2088&longitude=106.8456&method=20";

    fn dec1() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
    }

    fn jakarta() -> Region {
        Region {
            country: "ID".into(),
            tz: chrono_tz::Asia::Jakarta,
            kabkota: Some(KabKota {
                id: "1301".into(),
                lokasi: "KOTA JAKARTA".into(),
                lat: -6.2088,
                lon: 106.8456,
                tz: chrono_tz::Asia::Jakarta,
            }),
            lat: -6.2088,
            lon: 106.8456,
        }
    }

    fn makkah() -> Region {
        Region {
            country: "SA".into(),
            tz: chrono_tz::Asia::Riyadh,
            kabkota: None,
            lat: 21.4225,
            lon: 39.8262,
        }
    }

    #[test]
    fn uses_myquran_in_indonesia() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::with(MQ_URL, MYQURAN);
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        assert_eq!(svc.day(&jakarta(), dec1()).unwrap().source, Source::MyQuran);
    }

    #[test]
    fn falls_back_to_offline_when_all_fail() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::empty();
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        let d = svc.day(&jakarta(), dec1()).unwrap();
        assert_eq!(d.source, Source::Offline);
        let want = Utc.with_ymd_and_hms(2026, 12, 1, 4, 45, 0).unwrap();
        assert!((d.dzuhur - want).num_minutes().abs() <= 3);
    }

    #[test]
    fn myquran_broken_tries_aladhan() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::with(MQ_URL, r#"{"status":false}"#).and(AL_JAKARTA_URL, ALADHAN);
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        assert_eq!(
            svc.ensure_month(&jakarta(), 2026, 12).unwrap(),
            Source::Aladhan
        );
    }

    #[test]
    fn makkah_uses_aladhan_method_4() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::with(AL_MAKKAH_URL, ALADHAN);
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        let d = svc.day(&makkah(), dec1()).unwrap();
        assert_eq!(d.source, Source::Aladhan);
        assert_eq!(
            d.dzuhur,
            Utc.with_ymd_and_hms(2026, 12, 1, 9, 10, 0).unwrap()
        );
    }

    #[test]
    fn offline_month_is_retried_online() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let empty = FakeHttp::empty();
        let svc = ScheduleService {
            cfg: &cfg,
            http: &empty,
            store: &store,
        };
        assert_eq!(svc.day(&jakarta(), dec1()).unwrap().source, Source::Offline);
        let up = FakeHttp::with(MQ_URL, MYQURAN).and(MQ_JAN_URL, "{}");
        let svc = ScheduleService {
            cfg: &cfg,
            http: &up,
            store: &store,
        };
        svc.refresh(&jakarta(), dec1()).unwrap();
        assert_eq!(svc.day(&jakarta(), dec1()).unwrap().source, Source::MyQuran);
    }

    #[test]
    fn failed_retry_keeps_online_days() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let up = FakeHttp::with(MQ_URL, MYQURAN);
        let svc = ScheduleService {
            cfg: &cfg,
            http: &up,
            store: &store,
        };
        svc.ensure_month(&jakarta(), 2026, 12).unwrap(); // fixture: days 1-2 online, rest offline
        let down = FakeHttp::empty();
        let svc = ScheduleService {
            cfg: &cfg,
            http: &down,
            store: &store,
        };
        svc.ensure_month(&jakarta(), 2026, 12).unwrap();
        assert_eq!(svc.day(&jakarta(), dec1()).unwrap().source, Source::MyQuran);
    }

    #[test]
    fn month_end_reaches_next_month() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::empty();
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        let jan1 = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        assert_eq!(svc.day(&jakarta(), jan1).unwrap().source, Source::Offline);
    }

    #[test]
    fn corrupt_cache_row_self_heals() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::empty();
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        svc.day(&jakarta(), dec1()).unwrap();
        store.exec_raw("UPDATE schedules SET subuh='garbage' WHERE date='2026-12-01'");
        assert!(matches!(
            store.get_schedule(&jakarta().key(), dec1()),
            Err(StoreError::Corrupt(_))
        ));
        assert_eq!(svc.day(&jakarta(), dec1()).unwrap().source, Source::Offline);
    }

    #[test]
    fn invalid_month_is_noop() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::empty();
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        for m in [0, 13] {
            assert_eq!(
                svc.ensure_month(&jakarta(), 2026, m).unwrap(),
                Source::Offline
            );
        }
    }

    #[test]
    fn high_latitude_month_fills_offline() {
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::empty();
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        let london = Region {
            country: "GB".into(),
            tz: chrono_tz::Europe::London,
            kabkota: None,
            lat: 51.5074,
            lon: -0.1278,
        };
        svc.ensure_month(&london, 2026, 6).unwrap();
        let jun21 = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        assert_eq!(svc.day(&london, jun21).unwrap().source, Source::Offline);
    }

    #[test]
    fn myquran_times_use_kabkota_tz() {
        // GPS tz is WIB, the kabkota (1705 Jembrana) is WITA: 11:45 means 11:45 UTC+8.
        let (cfg, store) = (Config::embedded(), Store::open_in_memory().unwrap());
        let http = FakeHttp::with(
            "https://api.myquran.com/v2/sholat/jadwal/1705/2026/12",
            MYQURAN,
        );
        let svc = ScheduleService {
            cfg: &cfg,
            http: &http,
            store: &store,
        };
        let mut r = jakarta();
        let k = r.kabkota.as_mut().unwrap();
        k.id = "1705".into();
        k.tz = chrono_tz::Asia::Makassar;
        let d = svc.day(&r, dec1()).unwrap();
        assert_eq!(d.source, Source::MyQuran);
        assert_eq!(
            d.dzuhur,
            Utc.with_ymd_and_hms(2026, 12, 1, 3, 45, 0).unwrap()
        );
    }
}
