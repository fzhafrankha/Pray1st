//! `Engine`: the single facade the Android/desktop shells call.
//! location -> region -> schedules -> lock windows -> lock phase, plus proof, settings, history.
use std::collections::BTreeSet;
use std::sync::OnceLock;

use chrono::{DateTime, Duration, Utc};

use crate::config::Config;
use crate::countdown::{Countdown, countdown};
use crate::http::HttpGet;
use crate::lock::{LockWindow, windows_at, windows_for};
use crate::model::{DaySchedule, Prayer};
use crate::photo::{PhotoError, photo_is_usable};
use crate::records::{
    DeviceIdentity, DeviceKind, Language, PrayerKey, ProofKind, Settings, Status, UnlockEvent,
    final_status, is_unlocked, proof_time,
};
use crate::region::{KabKota, Region, RegionResolver, distance_km};
use crate::schedule::ScheduleService;
use crate::store::{Store, StoreError};

/// Process-wide: building a resolver loads boundary + timezone data once.
static RESOLVER: OnceLock<RegionResolver> = OnceLock::new();

fn resolver() -> &'static RegionResolver {
    RESOLVER.get_or_init(RegionResolver::new)
}

/// Manual area choice (desktop): Indonesian kab/kota by name, see `RegionResolver::search`.
pub fn kabkota_search(query: &str, limit: usize) -> Vec<KabKota> {
    resolver().search(query, limit)
}

pub fn kabkota_by_id(id: &str) -> Option<KabKota> {
    resolver().by_id(id)
}

#[derive(Debug, Clone, PartialEq)]
pub enum LockPhase {
    Free,
    Locked {
        key: PrayerKey,
        lock_start: DateTime<Utc>,
        prayer_start: DateTime<Utc>,
        end: DateTime<Utc>,
        proof_open: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub phase: LockPhase,
    pub countdown: Option<Countdown>,
    pub today: Option<DaySchedule>,
    pub region: Option<Region>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RegionChange {
    Unchanged,
    Changed(Region),
}

#[derive(Debug, thiserror::Error)]
pub enum UnlockError {
    #[error("no active lock window")]
    NotLocked,
    #[error("prayer time has not started")]
    ProofNotOpen,
    #[error("proof kind not allowed on this device")]
    WrongDevice,
    #[error("jamak only allowed on Dzuhur or Maghrib")]
    JamakNotAllowed,
    #[error("photo rejected")]
    PhotoRejected,
    #[error("photo: {0}")]
    Photo(PhotoError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, thiserror::Error)]
pub enum LocationError {
    #[error("latitude/longitude not finite or out of range")]
    Invalid,
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("settings are locked while a lock window is active")]
    Locked,
    #[error("this app can never be allowed while locked")]
    NotAllowed,
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Everything derived from settings + schedules + events at one instant.
struct State {
    settings: Settings,
    today: Option<DaySchedule>,
    windows: Vec<LockWindow>,
    events: Vec<UnlockEvent>,
    active: Option<LockWindow>,
}

/// Shell contract:
/// - `new` never fails; an unreadable stored location starts with no region (`Free`).
/// - `set_location`: `LocationError::Invalid` for a non-finite or out-of-range fix (nothing
///   written); otherwise, like `refresh_schedules`, `Err` means the store could not be read or written;
///   network and source failures never surface (schedules fall back to offline calculation).
/// - `snapshot`: `Err` means a store failure (I/O, or a corrupt event/record/schedule row
///   that could not be healed). The shell should keep its last phase and retry; a corrupt
///   settings row is not an error (R13: defaults until the next setter rewrites it).
/// - `is_app_locked`: `AlwaysAllowed` apps (config `always_allowed`: WhatsApp, phone, contacts;
///   plus the runtime allow-list) are fail-open and
///   return `Ok(false)` without touching the store. For every other app `Err` is a store
///   failure and the shell decides (fail-closed recommended).
/// - `set_runtime_allowed` / `set_runtime_camera_apps`: in-memory only; each call replaces the
///   whole list. Runtime-allowed apps (launcher, keyboard, SystemUI) never lock, but cannot
///   override `never_allowed`. Runtime camera apps get the photo-capture grace like `camera_apps`.
/// - `submit_photo` / `press_done`: `Err` explains the rejection; `UnlockError::Store` is a
///   store failure and nothing was recorded unless the event write succeeded.
/// - setters: `SettingsError::Locked` / `NotAllowed` are user errors; `Store` is a store failure.
pub struct Engine {
    cfg: Config,
    store: Store,
    http: Box<dyn HttpGet>,
    device: DeviceIdentity,
    region: Option<Region>,
    capture_started: Option<DateTime<Utc>>,
    runtime_allowed: Vec<String>,
    runtime_camera: Vec<String>,
}

/// How the shell must treat an app, from config lists and the runtime allow-list only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppRule {
    AlwaysAllowed,
    NeverAllowed,
    UserChoice,
}

impl Engine {
    /// Restores the region from the stored last location. A failed store read starts with no
    /// region (phase `Free`) instead of failing construction; the next `set_location` fixes it.
    pub fn new(
        cfg: Config,
        store: Store,
        http: Box<dyn HttpGet>,
        device: DeviceIdentity,
    ) -> Engine {
        let region = store
            .last_location()
            .ok()
            .flatten()
            .map(|(lat, lon)| resolver().resolve(lat, lon));
        Engine {
            cfg,
            store,
            http,
            device,
            region,
            capture_started: None,
            runtime_allowed: Vec::new(),
            runtime_camera: Vec::new(),
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn set_location(
        &mut self,
        lat: f64,
        lon: f64,
        now: DateTime<Utc>,
    ) -> Result<RegionChange, LocationError> {
        if !((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)) {
            return Err(LocationError::Invalid);
        }
        // History starts at the first located moment; earlier windows are never finalized (R11).
        if self.store.history_start()?.is_none() {
            self.store.set_history_start(now)?;
        }
        if self.region.is_some()
            && let Some(last) = self.store.last_location()?
            && distance_km(last, (lat, lon)) < self.cfg.location.significant_change_km
        {
            return Ok(RegionChange::Unchanged);
        }
        let region = resolver().resolve(lat, lon);
        self.store.set_last_location(lat, lon)?;
        let changed = self.region.as_ref().is_none_or(|r| r.key() != region.key());
        self.region = Some(region.clone());
        if !changed {
            return Ok(RegionChange::Unchanged);
        }
        self.refresh_schedules(now)?;
        Ok(RegionChange::Changed(region))
    }

    /// Shell calls this hourly / when back online.
    pub fn refresh_schedules(&mut self, now: DateTime<Utc>) -> Result<(), StoreError> {
        match &self.region {
            Some(r) => self
                .schedules()
                .refresh(r, now.with_timezone(&r.tz).date_naive()),
            None => Ok(()),
        }
    }

    /// Also finalizes every ended window of yesterday/today that has no record yet and whose
    /// lock started at or after `history_start` (nothing before the first `set_location`).
    pub fn snapshot(&mut self, now: DateTime<Utc>) -> Result<Snapshot, StoreError> {
        let st = self.state(now)?;
        if let (Some(start), Some(first), Some(last)) = (
            self.store.history_start()?,
            st.windows.first(),
            st.windows.last(),
        ) {
            let recorded: BTreeSet<PrayerKey> = self
                .store
                .records_between(first.key.date, last.key.date)?
                .into_iter()
                .map(|(k, _)| k)
                .collect();
            for w in st
                .windows
                .iter()
                .filter(|w| w.lock_start >= start && w.end <= now)
            {
                if !recorded.contains(&w.key) {
                    let status = final_status(w.key, &st.events, st.settings.uzur);
                    let at = match status {
                        Status::TepatWaktu | Status::Jamak => proof_time(w.key, &st.events),
                        Status::Uzur | Status::Terlewat => None,
                    };
                    self.store.put_record_at(w.key, status, at)?;
                }
            }
        }
        let phase = st.active.map_or(LockPhase::Free, |w| LockPhase::Locked {
            key: w.key,
            lock_start: w.lock_start,
            prayer_start: w.prayer_start,
            end: w.end,
            proof_open: now >= w.prayer_start,
        });
        // `next` is always the next prayer; `until_lock` only if that window will lock here.
        let countdown = countdown(&st.windows, now).map(|mut c| {
            if st.settings.uzur || is_unlocked(c.next, &st.events, &self.device) {
                c.until_lock = None;
            }
            c
        });
        Ok(Snapshot {
            phase,
            countdown,
            today: st.today,
            region: self.region.clone(),
        })
    }

    /// Config lists and the runtime allow-list only; never reads the store.
    /// `never_allowed` beats the runtime list.
    pub fn app_rule(&self, app_id: &str) -> AppRule {
        let apps = &self.cfg.apps;
        let listed = |list: &[String]| list.iter().any(|a| a == app_id);
        if listed(&apps.always_allowed) {
            AppRule::AlwaysAllowed
        } else if listed(&apps.never_allowed) {
            AppRule::NeverAllowed
        } else if listed(&self.runtime_allowed) {
            AppRule::AlwaysAllowed
        } else {
            AppRule::UserChoice
        }
    }

    /// Replaces the runtime allow-list (launcher, keyboard, SystemUI...). Memory only.
    pub fn set_runtime_allowed(&mut self, ids: Vec<String>) {
        self.runtime_allowed = ids;
    }

    /// Replaces the runtime camera list (grace treated like `apps.camera_apps`). Memory only.
    pub fn set_runtime_camera_apps(&mut self, ids: Vec<String>) {
        self.runtime_camera = ids;
    }

    /// `AlwaysAllowed` apps are decided before any store read, so they are `Ok(false)` even
    /// when the store fails.
    pub fn is_app_locked(&mut self, app_id: &str, now: DateTime<Utc>) -> Result<bool, StoreError> {
        let rule = self.app_rule(app_id);
        if rule == AppRule::AlwaysAllowed {
            return Ok(false);
        }
        if self.state(now)?.active.is_none() {
            return Ok(false);
        }
        let apps = &self.cfg.apps;
        let grace = Duration::seconds(apps.photo_capture_grace_secs);
        let in_grace = self.capture_started.is_some_and(|t| now < t + grace);
        let is_camera = apps.camera_apps.iter().any(|a| a == app_id)
            || self.runtime_camera.iter().any(|a| a == app_id);
        // never_allowed apps ignore the user's allowed list (R12).
        let user_allowed =
            rule != AppRule::NeverAllowed && self.store.allowed_apps()?.contains(app_id);
        let camera_ok = in_grace && is_camera && rule != AppRule::NeverAllowed;
        Ok(!(camera_ok || user_allowed))
    }

    /// Opens the camera grace period (`apps.photo_capture_grace_secs`). Ignored unless this is
    /// the Primary device and a lock is active (a store error also ignores it).
    pub fn begin_photo_capture(&mut self, now: DateTime<Utc>) {
        if self.device.kind == DeviceKind::Primary
            && self.state(now).is_ok_and(|s| s.active.is_some())
        {
            self.capture_started = Some(now);
        }
    }

    /// Primary device only.
    pub fn submit_photo(
        &mut self,
        jpeg: &[u8],
        jamak: bool,
        now: DateTime<Utc>,
    ) -> Result<(), UnlockError> {
        self.submit_checked_photo(photo_is_usable(jpeg, &self.cfg.photo), jamak, now)
    }

    /// [`Self::submit_photo`] with the caller's `photo_is_usable(jpeg, &cfg.photo)` result, so
    /// the slow JPEG decode can run before locking a shared Engine. Primary device only.
    pub fn submit_checked_photo(
        &mut self,
        usable: Result<bool, PhotoError>,
        jamak: bool,
        now: DateTime<Utc>,
    ) -> Result<(), UnlockError> {
        let w = self.proof_target(DeviceKind::Primary, jamak, now)?;
        if !usable.map_err(UnlockError::Photo)? {
            return Err(UnlockError::PhotoRejected);
        }
        self.record_proof(w.key, ProofKind::Photo, jamak, now)
    }

    /// Linked device only.
    pub fn press_done(&mut self, jamak: bool, now: DateTime<Utc>) -> Result<(), UnlockError> {
        let w = self.proof_target(DeviceKind::Linked, jamak, now)?;
        self.record_proof(w.key, ProofKind::Button, jamak, now)
    }

    /// Turning uzur off is always allowed; turning it on is blocked while locked.
    pub fn set_uzur(&mut self, on: bool, now: DateTime<Utc>) -> Result<(), SettingsError> {
        if on {
            self.ensure_not_locked(now)?;
        }
        self.update_settings(now, |s| s.uzur = on)
    }

    /// UI language; allowed in any phase (it changes no lock).
    pub fn set_language(
        &mut self,
        language: Language,
        now: DateTime<Utc>,
    ) -> Result<(), SettingsError> {
        self.update_settings(now, |s| s.language = language)
    }

    /// Clamped to `lock.max_lead_minutes`.
    pub fn set_lead_minutes(
        &mut self,
        prayer: Prayer,
        minutes: u32,
        now: DateTime<Utc>,
    ) -> Result<(), SettingsError> {
        self.ensure_not_locked(now)?;
        let minutes = minutes.min(self.cfg.lock.max_lead_minutes);
        self.update_settings(now, |s| s.lead_minutes[prayer as usize] = minutes)
    }

    pub fn set_app_allowed(
        &mut self,
        app_id: &str,
        allowed: bool,
        now: DateTime<Utc>,
    ) -> Result<(), SettingsError> {
        if allowed && self.cfg.apps.never_allowed.iter().any(|a| a == app_id) {
            return Err(SettingsError::NotAllowed);
        }
        self.ensure_not_locked(now)?;
        Ok(self.store.set_app_allowed(app_id, allowed)?)
    }

    fn schedules(&self) -> ScheduleService<'_> {
        ScheduleService {
            cfg: &self.cfg,
            http: self.http.as_ref(),
            store: &self.store,
        }
    }

    /// Stored settings, or in-memory defaults (never written until a setter runs).
    /// A corrupt settings row counts as absent (R13); the next setter overwrites it.
    pub fn settings(&self) -> Result<Settings, StoreError> {
        let stored = match self.store.settings() {
            Err(StoreError::Corrupt(_)) => None,
            other => other?,
        };
        Ok(stored.unwrap_or(Settings {
            lead_minutes: [self.cfg.lock.default_lead_minutes; Prayer::ALL.len()],
            uzur: false,
            language: Language::System,
            updated_at: DateTime::<Utc>::UNIX_EPOCH,
        }))
    }

    fn update_settings(
        &self,
        now: DateTime<Utc>,
        f: impl FnOnce(&mut Settings),
    ) -> Result<(), SettingsError> {
        let mut s = self.settings()?;
        f(&mut s);
        s.updated_at = now;
        Ok(self.store.put_settings(&s)?)
    }

    fn ensure_not_locked(&self, now: DateTime<Utc>) -> Result<(), SettingsError> {
        match self.state(now)?.active {
            Some(_) => Err(SettingsError::Locked),
            None => Ok(()),
        }
    }

    /// Windows of yesterday and today (local dates in `region.tz`) decide the phase (R8);
    /// a window whose lock started before `history_start` is never active.
    /// Tomorrow's windows are appended only so the countdown crosses midnight; they cannot
    /// be active or ended yet.
    fn state(&self, now: DateTime<Utc>) -> Result<State, StoreError> {
        let settings = self.settings()?;
        let Some(region) = &self.region else {
            return Ok(State {
                settings,
                today: None,
                windows: Vec::new(),
                events: Vec::new(),
                active: None,
            });
        };
        let today = now.with_timezone(&region.tz).date_naive();
        let svc = self.schedules();
        let days = (-1..=2)
            .map(|i| svc.day(region, today + Duration::days(i)))
            .collect::<Result<Vec<_>, _>>()?;
        let windows: Vec<LockWindow> = days
            .windows(2)
            .flat_map(|p| windows_for(&p[0], &p[1], &settings.lead_minutes))
            .collect();
        let events = self.store.events_between(days[0].date, days[2].date)?;
        let active = if settings.uzur {
            None
        } else {
            // A window that started before the first install never locks (user decision D3);
            // like finalizing, history begins at `history_start`.
            let start = self.store.history_start()?;
            // Only yesterday's and today's windows can be active (R8).
            windows_at(&windows[..2 * Prayer::ALL.len()], now)
                .into_iter()
                .filter(|w| start.is_none_or(|s| w.lock_start >= s))
                .find(|w| !is_unlocked(w.key, &events, &self.device))
                .copied()
        };
        Ok(State {
            settings,
            today: Some(days[1].clone()),
            windows,
            events,
            active,
        })
    }

    /// Check order: device, active window, proof open, jamak eligibility.
    fn proof_target(
        &self,
        need: DeviceKind,
        jamak: bool,
        now: DateTime<Utc>,
    ) -> Result<LockWindow, UnlockError> {
        if self.device.kind != need {
            return Err(UnlockError::WrongDevice);
        }
        let w = self.state(now)?.active.ok_or(UnlockError::NotLocked)?;
        if now < w.prayer_start {
            return Err(UnlockError::ProofNotOpen);
        }
        if jamak && !matches!(w.key.prayer, Prayer::Dzuhur | Prayer::Maghrib) {
            return Err(UnlockError::JamakNotAllowed);
        }
        Ok(w)
    }

    fn record_proof(
        &mut self,
        key: PrayerKey,
        kind: ProofKind,
        jamak: bool,
        now: DateTime<Utc>,
    ) -> Result<(), UnlockError> {
        self.store.add_event(&UnlockEvent {
            key,
            device_id: self.device.id.clone(),
            kind,
            jamak,
            at: now,
        })?;
        self.store
            .put_record_at(key, Status::TepatWaktu, Some(now))?;
        if jamak {
            let partner = match key.prayer {
                Prayer::Dzuhur => Prayer::Ashar,
                _ => Prayer::Isya,
            };
            let pk = PrayerKey {
                date: key.date,
                prayer: partner,
            };
            self.store.put_record_at(pk, Status::Jamak, Some(now))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::DeviceKind;
    use crate::testutil::{FakeHttp, wib};

    const MQ_URL: &str = "https://api.myquran.com/v2/sholat/jadwal/1301/2026/12";
    const MYQURAN: &str = include_str!("../tests/fixtures/myquran_1301_2026_12.json");

    fn phone() -> Engine {
        let device = DeviceIdentity {
            id: "phone".into(),
            kind: DeviceKind::Primary,
        };
        let store = Store::open_in_memory().unwrap();
        let http = Box::new(FakeHttp::with(MQ_URL, MYQURAN));
        let mut e = Engine::new(Config::embedded(), store, http, device);
        e.set_location(-6.2088, 106.8456, wib(1, 0, 0)).unwrap();
        e
    }

    #[test]
    fn emergency_apps_fail_open_on_store_error() {
        let mut e = phone();
        e.store
            .exec_raw("INSERT INTO events VALUES ('2026-12-01','Subuh','d','Button',0,'garbage')");
        let t = wib(1, 11, 50);
        assert!(e.is_app_locked("com.instagram.android", t).is_err());
        assert!(!e.is_app_locked("com.whatsapp", t).unwrap());
        assert!(!e.is_app_locked("com.samsung.android.dialer", t).unwrap());
    }

    #[test]
    fn corrupt_settings_fall_back_to_defaults_and_get_repaired() {
        let mut e = phone();
        e.store
            .exec_raw("INSERT OR REPLACE INTO settings VALUES (1, 'not json')");
        assert!(matches!(
            e.snapshot(wib(1, 11, 50)).unwrap().phase,
            LockPhase::Locked { .. }
        ));
        e.set_lead_minutes(Prayer::Ashar, 20, wib(1, 9, 0)).unwrap();
        let s = e.store.settings().unwrap().unwrap();
        assert_eq!(s.lead_minutes, [10, 10, 20, 10, 10]);
    }

    #[test]
    fn runtime_allowed_fail_open_on_store_error() {
        let mut e = phone();
        e.set_runtime_allowed(vec!["com.google.android.apps.nexuslauncher".into()]);
        e.store
            .exec_raw("INSERT INTO events VALUES ('2026-12-01','Subuh','d','Button',0,'garbage')");
        let t = wib(1, 11, 50);
        assert!(e.is_app_locked("com.instagram.android", t).is_err());
        assert!(
            !e.is_app_locked("com.google.android.apps.nexuslauncher", t)
                .unwrap()
        );
    }
}
