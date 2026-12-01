//! `App`: the one per-process owner of the `Engine`, shared by UI, JNI and services.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use prayer_core::store::StoreError;
use prayer_core::{Config, DeviceIdentity, DeviceKind, Engine, HttpGet, PrayerKey, Store};

use crate::clock::{Clock, DebugJump, debug_target};
use crate::config::AndroidConfig;
use crate::proof::{self, ProofOutcome};
use crate::view::{
    NOTIFICATION_FALLBACK_TITLE, NotificationView, next_wake, notification_view, prayer_name,
};

pub const PROOF_ACCEPTED: &str = "Alhamdulillah, tercatat tepat waktu.";
pub const PROOF_CANCELLED: &str = "Foto dibatalkan. Ketuk “Foto bukti sholat” bila sudah siap.";
pub const CAMERA_TIMED_OUT: &str =
    "Kamera belum kembali. Ketuk “Foto bukti sholat” untuk mencoba lagi.";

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
    capture_started: Mutex<Option<DateTime<Utc>>>,
    outcome: Mutex<Option<ProofOutcome>>,
    accepted_at: Mutex<Option<DateTime<Utc>>>,
    last_refresh: Mutex<Option<DateTime<Utc>>>,
}

/// A panic while holding a lock must not brick the app: recover the guard.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl App {
    /// Opens `<files>/prayer.db` as the Primary device. A fresh `capture/started` marker
    /// (process died while the camera was open) reopens the camera grace.
    pub fn new(
        files: &Path,
        device_id: &str,
        http: Box<dyn HttpGet>,
        now: DateTime<Utc>,
    ) -> Result<App, StoreError> {
        let store = Store::open(&files.join("prayer.db"))?;
        let core_cfg = Config::embedded();
        let device = DeviceIdentity {
            id: device_id.into(),
            kind: DeviceKind::Primary,
        };
        let mut engine = Engine::new(core_cfg.clone(), store, http, device);
        let grace = Duration::seconds(core_cfg.apps.photo_capture_grace_secs);
        let started = proof::restore_marker(&files.join("capture"), now, grace);
        if let Some(at) = started {
            engine.begin_photo_capture(at);
        }
        Ok(App {
            cfg: AndroidConfig::embedded(),
            engine: Mutex::new(engine),
            core_cfg,
            files: files.to_path_buf(),
            clock: Clock::new(),
            capture_started: Mutex::new(started),
            outcome: Mutex::new(None),
            accepted_at: Mutex::new(None),
            last_refresh: Mutex::new(None),
        })
    }

    pub fn engine(&self) -> MutexGuard<'_, Engine> {
        lock(&self.engine)
    }

    fn capture_dir(&self) -> PathBuf {
        self.files.join("capture")
    }

    fn grace(&self) -> Duration {
        Duration::seconds(self.core_cfg.apps.photo_capture_grace_secs)
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// Opens the camera grace and persists it so it survives process death. Returns the
    /// capture id (start time in ms), which the capture's result must carry back.
    pub fn begin_capture(&self, now: DateTime<Utc>) -> i64 {
        self.engine().begin_photo_capture(now);
        if let Err(e) = proof::write_marker(&self.capture_dir(), now) {
            log::warn!("capture marker failed: {e}");
        }
        *lock(&self.capture_started) = Some(now);
        *lock(&self.outcome) = None;
        log::info!("capture start");
        now.timestamp_millis()
    }

    /// Ends capture `id` if it is the current one; `false` for a stale or finished capture.
    fn finish_capture(&self, id: i64) -> bool {
        let mut started = lock(&self.capture_started);
        if started.is_none_or(|t| t.timestamp_millis() != id) {
            log::info!("capture stale ignored");
            return false;
        }
        *started = None;
        proof::clear_marker(&self.capture_dir());
        true
    }

    /// `None` when `id` is stale (its photo is deleted); otherwise `Err` is the user-facing
    /// message. The journal is written after the Engine lock is released.
    pub fn submit_photo(
        &self,
        id: i64,
        pending: &Path,
        jamak: bool,
        now: DateTime<Utc>,
    ) -> Option<Result<PrayerKey, String>> {
        if !self.finish_capture(id) {
            let _ = std::fs::remove_file(pending);
            return None;
        }
        let r = proof::submit(|| self.engine(), &self.core_cfg.photo, pending, jamak, now);
        let outcome = match &r {
            Ok((k, jpeg)) => {
                let journal = self.files.join("journal");
                if let Err(e) =
                    proof::save_journal(pending, jpeg, &journal, *k, self.cfg.ui.thumb_px)
                {
                    log::warn!("journal save failed: {e}");
                }
                let photo = proof::journal_paths(&journal, *k).0;
                let p = prayer_name(k.prayer);
                log::info!("proof ok key={}/{p} journal={}", k.date, photo.display());
                *lock(&self.accepted_at) = Some(now);
                ProofOutcome::Accepted(*k)
            }
            Err(m) => {
                let _ = std::fs::remove_file(pending);
                log::info!("proof rejected: {m}");
                ProofOutcome::Rejected(m.clone())
            }
        };
        *lock(&self.outcome) = Some(outcome);
        Some(r.map(|(k, _)| k))
    }

    /// Ignored when `id` is stale.
    pub fn cancel_capture(&self, id: i64) {
        if self.finish_capture(id) {
            *lock(&self.outcome) = Some(ProofOutcome::Cancelled);
            log::info!("capture cancelled");
        }
    }

    /// Lock-screen message about the last capture ("" when there is nothing to say).
    pub fn proof_message(&self, now: DateTime<Utc>) -> String {
        match &*lock(&self.outcome) {
            Some(ProofOutcome::Accepted(_)) => PROOF_ACCEPTED.into(),
            Some(ProofOutcome::Rejected(m)) => m.clone(),
            Some(ProofOutcome::Cancelled) => PROOF_CANCELLED.into(),
            None if proof::capture_timed_out(*lock(&self.capture_started), now, self.grace()) => {
                CAMERA_TIMED_OUT.into()
            }
            None => String::new(),
        }
    }

    /// Home confirmation for `confirm_secs` after an accepted proof ("" otherwise).
    pub fn home_confirmation(&self, now: DateTime<Utc>) -> String {
        let window = Duration::seconds(self.cfg.ui.confirm_secs);
        match *lock(&self.accepted_at) {
            Some(t) if now >= t && now - t < window => PROOF_ACCEPTED.into(),
            _ => String::new(),
        }
    }

    /// Called once the lock is over, so the next lock starts without a stale message.
    pub fn clear_proof_state(&self) {
        let had_state = lock(&self.outcome).take().is_some();
        if lock(&self.capture_started).take().is_some() || had_state {
            proof::clear_marker(&self.capture_dir());
        }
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

    /// Period of the schedule refresh (alarms and the in-process tick).
    pub fn refresh_interval(&self) -> Duration {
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

    /// One status tick (`Tick.kt`): refresh when due, then one snapshot (which also
    /// finalizes ended windows) for the notification and the next alarm. Times returned are
    /// device wall time (`Clock::to_real`).
    pub fn service_tick(&self, now: DateTime<Utc>, guard_active: bool) -> ServiceState {
        self.refresh_if_due(now);
        let every = self.refresh_interval();
        let snap = self.engine().snapshot(now);
        let mut st = match snap {
            Ok(s) => ServiceState {
                view: notification_view(&s, now, guard_active),
                next_wake: next_wake(&s, now, every),
            },
            Err(e) => {
                log::warn!("service snapshot failed: {e}");
                ServiceState::fallback(now + every)
            }
        };
        st.view.countdown_to = st.view.countdown_to.map(|t| self.clock.to_real(t));
        st.next_wake = self.clock.to_real(st.next_wake);
        st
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

/// What the status notification shows and when the tick wakes next, in device wall time.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceState {
    pub view: NotificationView,
    pub next_wake: DateTime<Utc>,
}

impl ServiceState {
    /// No data (no `App`, store error): app name, no countdown, wake at `next_wake`.
    pub fn fallback(next_wake: DateTime<Utc>) -> ServiceState {
        ServiceState {
            view: NotificationView {
                title: NOTIFICATION_FALLBACK_TITLE.into(),
                text: String::new(),
                countdown_to: None,
            },
            next_wake,
        }
    }

    /// `[title, text, countdownTargetMs (-1 = none), nextWakeMs]` for the JNI.
    pub fn lines(self) -> [String; 4] {
        let ms = |t: DateTime<Utc>| t.timestamp_millis().to_string();
        [
            self.view.title,
            self.view.text,
            self.view.countdown_to.map_or("-1".into(), ms),
            ms(self.next_wake),
        ]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::{jakarta_app, temp_dir};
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
    fn no_app_text_and_confirmation() {
        assert_eq!(NO_APP_TEXT, "Gagal membuka data aplikasi");
        assert_eq!(PROOF_ACCEPTED, "Alhamdulillah, tercatat tepat waktu.");
        let a = jakarta_app(&temp_dir("confirm"));
        assert_eq!(a.home_confirmation(wib(1, 11, 50)), "");
        let p = a.files.join("pending.jpg");
        std::fs::write(&p, b"x").unwrap();
        let id = a.begin_capture(wib(1, 11, 50));
        assert!(
            a.submit_photo(id, &p, false, wib(1, 11, 50))
                .unwrap()
                .is_err()
        );
        assert_eq!(a.home_confirmation(wib(1, 11, 50)), ""); // rejected: nothing
        std::fs::write(&p, prayer_core::testutil::textured_jpeg()).unwrap();
        let id = a.begin_capture(wib(1, 11, 51));
        assert!(
            a.submit_photo(id, &p, false, wib(1, 11, 51))
                .unwrap()
                .is_ok()
        );
        let t = wib(1, 11, 51);
        let secs = a.cfg.ui.confirm_secs;
        assert_eq!(
            a.home_confirmation(t + Duration::seconds(secs - 1)),
            PROOF_ACCEPTED
        );
        assert_eq!(a.home_confirmation(t + Duration::seconds(secs)), "");
    }

    #[test]
    fn refresh_schedules_reports_region_and_source() {
        let a = jakarta_app(&temp_dir("refresh"));
        assert_eq!(
            a.refresh_schedules(wib(1, 9, 0)),
            "schedules refreshed region=ID:1301 source=MyQuran"
        );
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

    #[test]
    fn service_tick_converts_to_device_time() {
        let a = jakarta_app(&temp_dir("service_tick"));
        let t = wib(1, 11, 21);
        let st = a.service_tick(t, true);
        assert_eq!(st.view.title, "Dzuhur 11:45");
        assert_eq!(st.view.countdown_to, Some(wib(1, 11, 35)));
        assert_eq!(st.next_wake, wib(1, 11, 35));
        a.clock.shift(Duration::minutes(10)); // debug clock 10 min ahead of the device
        let st = a.service_tick(t, false);
        assert_eq!(st.view.countdown_to, Some(wib(1, 11, 25)));
        assert_eq!(st.next_wake, wib(1, 11, 25));
        let l = st.lines();
        assert_eq!(l[2], wib(1, 11, 25).timestamp_millis().to_string());
        assert_eq!(
            l[1],
            "Penjaga kunci mati — buka aplikasi untuk mengaktifkan"
        );
        let none = ServiceState::fallback(wib(1, 12, 0)).lines();
        assert_eq!(none[..3], ["Pengingat Sholat", "", "-1"]);
    }

    #[test]
    fn refresh_if_due_respects_interval() {
        let a = jakarta_app(&temp_dir("refresh_due"));
        let t = wib(1, 9, 0);
        assert!(a.refresh_if_due(t));
        assert!(!a.refresh_if_due(t + Duration::minutes(30)));
        assert!(a.refresh_if_due(t + Duration::minutes(60)));
        // Clock set back (TIME_SET / debug reset): refresh rather than wait an extra hour.
        assert!(a.refresh_if_due(t));
    }
}
