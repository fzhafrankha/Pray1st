//! `App`: the one per-process owner of the `Engine` (this computer as a `Linked` device).
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use pray1st_core::store::StoreError;
use pray1st_core::{
    Config, DeviceIdentity, DeviceKind, Engine, HttpGet, Language, SettingsError, Store,
};
use pray1st_ui::clock::{Clock, DebugJump, debug_target};
use pray1st_ui::i18n::{Loc, device_loc};

use crate::config::DesktopConfig;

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
mod tests {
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
    fn device_id_is_stable() {
        let d = temp_dir("device-id");
        let id = device_id(&d);
        assert!(id.starts_with("desktop-"));
        assert_eq!(device_id(&d), id);
    }
}
