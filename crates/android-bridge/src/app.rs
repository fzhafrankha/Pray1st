//! `App`: the one per-process owner of the `Engine`, shared by UI, JNI and services.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use prayer_core::store::StoreError;
use prayer_core::{
    Config, DeviceIdentity, DeviceKind, Engine, HttpGet, LockPhase, Snapshot, Store,
};

use crate::clock::{Clock, DebugJump, debug_target};
use crate::config::AndroidConfig;

/// Shown when `Native.init` could not open the store (no `App`).
pub const NO_APP_TEXT: &str = "Gagal membuka data aplikasi";

pub static APP: OnceLock<App> = OnceLock::new();

pub fn app() -> Option<&'static App> {
    APP.get()
}

pub struct App {
    pub cfg: AndroidConfig,
    pub core_cfg: Config,
    pub files: PathBuf,
    pub clock: Clock,
    engine: Mutex<Engine>,
}

impl App {
    /// Opens `<files>/prayer.db` as the Primary device.
    pub fn new(
        files: &Path,
        device_id: &str,
        http: Box<dyn HttpGet>,
        _now: DateTime<Utc>,
    ) -> Result<App, StoreError> {
        let store = Store::open(&files.join("prayer.db"))?;
        let core_cfg = Config::embedded();
        let device = DeviceIdentity {
            id: device_id.into(),
            kind: DeviceKind::Primary,
        };
        Ok(App {
            cfg: AndroidConfig::embedded(),
            engine: Mutex::new(Engine::new(core_cfg.clone(), store, http, device)),
            core_cfg,
            files: files.to_path_buf(),
            clock: Clock::new(),
        })
    }

    /// A panic while holding the lock must not brick the enforcer: recover the guard.
    pub fn engine(&self) -> MutexGuard<'_, Engine> {
        self.engine.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// Debug hook: applies `debug_target` to the clock; returns the log line.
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
            _ => return format!("debug jump={cmd} ignored"),
        }
        let now = self.now();
        let offset = (now - self.clock.to_real(now)).num_seconds();
        format!(
            "debug jump={cmd} offset={offset}s now={}",
            now.to_rfc3339_opts(SecondsFormat::Secs, true)
        )
    }
}

/// No `App` -> false (fail-open: cannot tell WhatsApp from the launcher); store error -> true.
pub fn lock_decision(r: Option<Result<bool, StoreError>>) -> bool {
    match r {
        None => false,
        Some(Err(_)) => true,
        Some(Ok(b)) => b,
    }
}

/// Temporary home status (replaced by the real screens): `<Free|Locked <Sholat>> | <region|none>`.
pub fn status_line(snap: &Snapshot) -> String {
    let phase = match &snap.phase {
        LockPhase::Free => "Free".to_string(),
        LockPhase::Locked { key, .. } => format!("Locked {:?}", key.prayer),
    };
    let region = snap.region.as_ref().map_or("none".to_string(), |r| r.key());
    format!("{phase} | {region}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::{jakarta_app, phone_engine, temp_dir};
    use prayer_core::testutil::{FakeHttp, wib};

    #[test]
    fn lock_decision_fail_modes() {
        assert!(!lock_decision(None));
        assert!(lock_decision(Some(Err(StoreError::Corrupt("x".into())))));
        assert!(!lock_decision(Some(Ok(false))));
    }

    #[test]
    fn app_persists_engine_in_files_dir() {
        let dir = temp_dir("app_persists");
        let a = jakarta_app(&dir);
        assert!(
            a.engine()
                .is_app_locked("com.instagram.android", wib(1, 11, 50))
                .unwrap()
        );
        drop(a);
        let b = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 11, 50)).unwrap();
        assert!(
            b.engine()
                .snapshot(wib(1, 11, 50))
                .unwrap()
                .region
                .is_some()
        );
    }

    #[test]
    fn status_line_texts() {
        let mut e = phone_engine();
        assert_eq!(
            status_line(&e.snapshot(wib(1, 11, 21)).unwrap()),
            "Free | ID:1301"
        );
        assert_eq!(
            status_line(&e.snapshot(wib(1, 11, 50)).unwrap()),
            "Locked Dzuhur | ID:1301"
        );
        assert_eq!(NO_APP_TEXT, "Gagal membuka data aplikasi");
    }

    #[test]
    fn debug_jump_shifts_clock_and_reports() {
        let a = jakarta_app(&temp_dir("debug_jump"));
        assert_eq!(a.debug_jump("bogus"), "debug jump=bogus ignored");
        // Valid Duration, but now() would leave the DateTime range.
        assert_eq!(
            a.debug_jump("+9000000000000"),
            "debug jump=+9000000000000 ignored"
        );
        assert!(
            a.debug_jump("+90")
                .starts_with("debug jump=+90 offset=90s now=")
        );
        assert!(
            a.debug_jump("-30")
                .starts_with("debug jump=-30 offset=60s now=")
        );
        assert!(
            a.debug_jump("reset")
                .starts_with("debug jump=reset offset=0s now=")
        );
    }
}
