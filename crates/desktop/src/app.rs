//! `App`: the one per-process owner of the `Engine` (this computer as a `Linked` device).
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use pray1st_core::engine::UnlockError;
use pray1st_core::store::StoreError;
use pray1st_core::{
    Config, DeviceIdentity, DeviceKind, Engine, HttpGet, Language, LocationError, LockPhase,
    PrayerKey, RegionChange, SettingsError, Store,
};
use pray1st_ui::clock::{Clock, DebugJump, debug_target};
use pray1st_ui::i18n::{K, Loc, device_loc};
use pray1st_ui::proof_text::unlock_message;
use pray1st_ui::settings_view::change_lead;
use pray1st_ui::view::prayer_name;

use crate::config::DesktopConfig;
use crate::location::{LocSource, may_replace, rounded};

pub struct App {
    pub cfg: DesktopConfig,
    pub core_cfg: Config,
    pub data: PathBuf,
    pub clock: Clock,
    engine: Mutex<Engine>,
    last_refresh: Mutex<Option<DateTime<Utc>>>,
    /// Stored language choice, cached so the per-second tick needs no store read.
    language: Mutex<Language>,
    /// Stored uzur mode, cached for the same reason.
    uzur: Mutex<bool>,
    /// Which source set the location in this session (`None`: only a stored one).
    loc_source: Mutex<Option<LocSource>>,
    /// Stored lock lead minutes per prayer (tray line), cached for the same reason.
    lead_minutes: Mutex<[u32; 5]>,
}

/// An accepted "I have prayed" for the "Proof accepted" screen; in memory only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Receipt {
    pub key: PrayerKey,
    pub at: DateTime<Utc>,
    pub jamak: bool,
}

/// The unlock error as shown on a computer: the button replaces the photo, so "not yet"
/// talks about the button.
pub fn desktop_unlock_message(e: &UnlockError) -> K {
    match e {
        UnlockError::ProofNotOpen => K::DProofNotOpen,
        e => unlock_message(e),
    }
}

/// A panic while holding a lock must not brick the app: recover the guard.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// `<data>/device-id`, created once.
// shortcut: unique enough for one user; plan 4 uses the server's id when linking.
fn device_id(data: &Path) -> String {
    let path = data.join("device-id");
    if let Some(id) = std::fs::read_to_string(&path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        return id;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let id = format!(
        "desktop-{:016x}",
        nanos ^ (u64::from(std::process::id()) << 32)
    );
    if let Err(e) = std::fs::write(&path, &id) {
        log::warn!("device-id not saved: {e}");
    }
    id
}

impl App {
    /// Opens `<data>/prayer.db` as a `Linked` device; the OS app lists replace core's
    /// Android lists (no camera apps on a computer).
    pub fn new(
        data: &Path,
        cfg: DesktopConfig,
        http: Box<dyn HttpGet>,
        _now: DateTime<Utc>,
    ) -> Result<App, StoreError> {
        std::fs::create_dir_all(data).map_err(|e| StoreError::Corrupt(e.to_string()))?;
        let store = Store::open(&data.join("prayer.db"))?;
        let mut core_cfg = Config::embedded();
        let os = cfg.apps.current();
        core_cfg.apps.always_allowed = os.always_allowed.clone();
        core_cfg.apps.never_allowed = os.never_allowed.clone();
        core_cfg.apps.camera_apps.clear();
        let device = DeviceIdentity {
            id: device_id(data),
            kind: DeviceKind::Linked,
        };
        let engine = Engine::new(core_cfg.clone(), store, http, device);
        let stored = engine.settings();
        let language = stored.as_ref().map_or(Language::System, |s| s.language);
        let lead_minutes = stored
            .as_ref()
            .map_or([core_cfg.lock.default_lead_minutes; 5], |s| s.lead_minutes);
        let uzur = stored.is_ok_and(|s| s.uzur);
        Ok(App {
            cfg,
            core_cfg,
            data: data.to_path_buf(),
            clock: Clock::new(),
            engine: Mutex::new(engine),
            last_refresh: Mutex::new(None),
            language: Mutex::new(language),
            uzur: Mutex::new(uzur),
            lead_minutes: Mutex::new(lead_minutes),
            loc_source: Mutex::new(None),
        })
    }

    pub fn engine(&self) -> MutexGuard<'_, Engine> {
        lock(&self.engine)
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    pub fn language(&self) -> Language {
        *lock(&self.language)
    }

    /// Language and clock format of every screen and message.
    pub fn loc(&self) -> Loc {
        device_loc(self.language())
    }

    pub fn set_language(&self, l: Language, now: DateTime<Utc>) -> Result<(), SettingsError> {
        self.engine().set_language(l, now)?;
        *lock(&self.language) = l;
        Ok(())
    }

    pub fn uzur(&self) -> bool {
        *lock(&self.uzur)
    }

    pub fn lead_minutes(&self) -> [u32; 5] {
        *lock(&self.lead_minutes)
    }

    /// One -/+ press on the lead minutes of `Prayer::ALL[index]` (refused while locked).
    pub fn change_lead(
        &self,
        index: usize,
        delta: i32,
        now: DateTime<Utc>,
    ) -> Result<(), SettingsError> {
        let mut e = self.engine();
        change_lead(&mut e, index, delta, self.cfg.ui.lead_step_minutes, now)?;
        *lock(&self.lead_minutes) = e.settings()?.lead_minutes;
        Ok(())
    }

    pub fn set_uzur(&self, on: bool, now: DateTime<Utc>) -> Result<(), SettingsError> {
        self.engine().set_uzur(on, now)?;
        *lock(&self.uzur) = on;
        Ok(())
    }

    /// Re-reads the schedules (background fetches are ready in `DeferredHttp` by now);
    /// logs and returns the outcome line.
    pub fn refresh_schedules(&self, now: DateTime<Utc>) -> String {
        let mut e = self.engine();
        let line = match e.refresh_schedules(now).and_then(|()| e.snapshot(now)) {
            Ok(s) => format!(
                "schedules refreshed region={} source={}",
                s.region.map_or("none".into(), |r| r.key()),
                s.today.map_or("none".into(), |d| format!("{:?}", d.source)),
            ),
            Err(err) => format!("refresh failed: {err}"),
        };
        log::info!("{line}");
        line
    }

    fn refresh_interval(&self) -> Duration {
        Duration::minutes(self.cfg.schedule.refresh_interval_mins)
    }

    /// `refresh_schedules` unless the last one was less than `refresh_interval_mins` ago;
    /// `true` when it refreshed. A clock set back past the last refresh counts as due.
    pub fn refresh_if_due(&self, now: DateTime<Utc>) -> bool {
        {
            let mut last = lock(&self.last_refresh);
            if last.is_some_and(|t| t <= now && now - t < self.refresh_interval()) {
                return false;
            }
            *last = Some(now);
        }
        self.refresh_schedules(now);
        true
    }

    /// "I have prayed" for `shown`, the prayer the pressed button belonged to: records it (and
    /// its jamak partner) and lifts the lock on this computer. A press never proves another
    /// prayer: when the lock moved on (window boundary, a second click after the first proof)
    /// it is refused. `Err` is the message to show.
    pub fn press_done(
        &self,
        shown: PrayerKey,
        jamak: bool,
        now: DateTime<Utc>,
    ) -> Result<Receipt, K> {
        let mut e = self.engine();
        let key = match e.snapshot(now) {
            Ok(s) => match s.phase {
                LockPhase::Locked { key, .. } => key,
                LockPhase::Free => return Err(K::NotLocked),
            },
            Err(err) => return Err(desktop_unlock_message(&UnlockError::Store(err))),
        };
        if key != shown {
            return Err(K::DProofMoved);
        }
        e.press_done(jamak, now)
            .map_err(|err| desktop_unlock_message(&err))?;
        log::info!(
            "proof button {}/{} jamak={jamak}",
            key.date,
            prayer_name(key.prayer)
        );
        Ok(Receipt {
            key,
            at: now,
            jamak,
        })
    }

    /// Sets the location from `src` unless a better source already did (OS > manual > IP);
    /// an ignored source gives `Ok(Unchanged)` without touching the Engine.
    pub fn set_location(
        &self,
        lat: f64,
        lon: f64,
        src: LocSource,
        now: DateTime<Utc>,
    ) -> Result<RegionChange, LocationError> {
        let mut cur = lock(&self.loc_source);
        if !may_replace(*cur, src) {
            return Ok(RegionChange::Unchanged);
        }
        let r = self.engine().set_location(lat, lon, now)?;
        *cur = Some(src);
        if src != LocSource::Manual {
            log::info!(
                "location: {} {}",
                if src == LocSource::Os { "os" } else { "ip" },
                rounded((lat, lon))
            );
        }
        Ok(r)
    }

    pub fn loc_source(&self) -> Option<LocSource> {
        *lock(&self.loc_source)
    }

    /// Whether the app `id` must be pushed away now; `Err` is a store failure (the caller
    /// fails closed).
    pub fn is_locked_app(&self, id: &str, now: DateTime<Utc>) -> Result<bool, StoreError> {
        self.engine().is_app_locked(id, now)
    }

    /// Debug hook (`--cmd "jump …"`): applies `debug_target` to the clock; returns the log line.
    pub fn debug_jump(&self, cmd: &str) -> String {
        let now = self.now();
        let margin = Duration::seconds(self.cfg.debug.jump_margin_secs);
        let jump = self
            .engine()
            .snapshot(now)
            .ok()
            .and_then(|s| debug_target(&s, now, cmd, margin));
        match jump {
            Some(DebugJump::By(d)) if self.clock.shift(d) => {}
            Some(DebugJump::Reset) => self.clock.reset(),
            _ => return format!("debug jump {cmd} ignored"),
        }
        let now = self.now();
        let offset = (now - self.clock.to_real(now)).num_seconds();
        format!(
            "debug jump {cmd} offset={offset}s now={}",
            now.to_rfc3339_opts(SecondsFormat::Secs, true)
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use pray1st_core::AppRule;
    use pray1st_core::testutil::{FakeHttp, wib};
    use pray1st_ui::testsupport::temp_dir;

    #[cfg(target_os = "macos")]
    #[test]
    fn app_is_linked_and_uses_os_app_lists() {
        let a = App::new(
            &temp_dir("app"),
            DesktopConfig::embedded(),
            Box::new(FakeHttp::empty()),
            wib(1, 9, 0),
        )
        .unwrap();
        let e = a.engine();
        assert_eq!(e.app_rule("id.pray1st.desktop"), AppRule::AlwaysAllowed);
        assert_eq!(e.app_rule("com.whatsapp"), AppRule::UserChoice); // Android lists do not apply
    }

    #[test]
    fn prayed_before_time_is_refused_with_desktop_text() {
        let a = crate::testsupport::desktop_app_jakarta(&temp_dir("prayed-early"));
        let k = a.press_done(dzuhur(), false, wib(1, 11, 40)).unwrap_err();
        assert_eq!(
            Loc::ID.t(k),
            "Waktu sholat belum masuk. Tombol bisa ditekan setelah waktunya tiba."
        );
        assert_eq!(
            Loc::EN.t(k),
            "Prayer time has not begun. The button works once the time has come."
        );
        let k = a.press_done(dzuhur(), false, wib(1, 9, 0)).unwrap_err();
        assert_eq!(Loc::ID.t(k), "Tidak ada kunci yang aktif.");
    }

    #[test]
    fn prayed_after_time_records_and_frees() {
        let a = crate::testsupport::desktop_app_jakarta(&temp_dir("prayed"));
        let r = a.press_done(dzuhur(), true, wib(1, 11, 50)).unwrap();
        assert_eq!(r.key.prayer, pray1st_core::Prayer::Dzuhur);
        assert!(r.jamak);
        assert_eq!(
            a.engine().snapshot(wib(1, 11, 51)).unwrap().phase,
            LockPhase::Free
        );
        // Ashar went with the jamak.
        let s = a.engine().snapshot(wib(1, 15, 20)).unwrap();
        assert_eq!(s.phase, LockPhase::Free);
    }

    /// Today's Dzuhur in the Jakarta fixture.
    pub(crate) fn dzuhur() -> PrayerKey {
        PrayerKey {
            date: chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            prayer: pray1st_core::Prayer::Dzuhur,
        }
    }

    /// Regression (plan 3 wave 2 report): one click must record only the prayer it was shown
    /// for. A repeated press after the proof, or a press that lands after the lock moved on
    /// to the next prayer, records nothing.
    #[test]
    fn one_press_proves_only_the_shown_prayer() {
        let a = crate::testsupport::desktop_app_jakarta(&temp_dir("one-press"));
        let records = |a: &App| {
            a.engine()
                .store()
                .records_between(dzuhur().date, dzuhur().date)
                .unwrap()
                .into_iter()
                .filter(|(_, st)| *st != pray1st_core::Status::Terlewat)
                .count()
        };
        a.press_done(dzuhur(), false, wib(1, 11, 50)).unwrap();
        assert_eq!(
            a.press_done(dzuhur(), false, wib(1, 11, 50)),
            Err(K::NotLocked)
        );
        assert_eq!(records(&a), 1);
        // 15:10 Dzuhur's window ends and Ashar's prayer time begins; Ashar is unproven.
        let b = crate::testsupport::desktop_app_jakarta(&temp_dir("one-press-moved"));
        let k = b.press_done(dzuhur(), false, wib(1, 15, 10)).unwrap_err();
        assert_eq!(
            (Loc::ID.t(k), Loc::EN.t(k)),
            (
                "Kunci sudah berganti ke sholat berikutnya. Tekan lagi setelah sholat itu.",
                "The lock moved on to the next prayer. Press again after that prayer."
            )
        );
        assert_eq!(records(&b), 0);
        assert!(matches!(
            b.engine().snapshot(wib(1, 15, 10)).unwrap().phase,
            LockPhase::Locked { key, .. } if key.prayer == pray1st_core::Prayer::Ashar
        ));
    }

    #[test]
    fn lead_change_updates_the_tray_cache_and_is_refused_while_locked() {
        let a = crate::testsupport::desktop_app_jakarta(&temp_dir("lead"));
        a.change_lead(1, 2, wib(1, 9, 0)).unwrap();
        assert_eq!(a.lead_minutes()[1], 20);
        assert!(matches!(
            a.change_lead(1, 1, wib(1, 11, 30)),
            Err(SettingsError::Locked)
        ));
        assert_eq!(a.lead_minutes()[1], 20);
    }

    #[test]
    fn device_id_is_stable() {
        let d = temp_dir("device-id");
        let id = device_id(&d);
        assert!(id.starts_with("desktop-"));
        assert_eq!(device_id(&d), id);
    }
}
