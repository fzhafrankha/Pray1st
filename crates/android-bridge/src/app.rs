//! `App`: the one per-process owner of the `Engine`, shared by UI, JNI and services.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use pray1st_core::store::StoreError;
use pray1st_core::{
    Config, DeviceIdentity, DeviceKind, Engine, HttpGet, Language, PrayerKey, SettingsError, Store,
};

use crate::clock::{Clock, DebugJump, debug_target};
use crate::config::AndroidConfig;
use crate::i18n::{K, Loc, device_loc};
use crate::proof::{self, ProofOutcome};
use crate::view::{
    NotificationView, countdown_format, countdown_wakes, media_hold, next_wake, notification_view,
    prayer_name,
};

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
    /// The last accepted proof, until the UI takes it for the "Proof accepted" screen.
    receipt: Mutex<Option<Receipt>>,
    last_refresh: Mutex<Option<DateTime<Utc>>>,
    /// Stored language choice, cached so the per-second UI tick needs no store read.
    language: Mutex<Language>,
    /// Stored uzur mode, cached for the same reason (Home badge).
    uzur: Mutex<bool>,
    /// The prayer of the lock last shown (`enter_lock`).
    lock_key: Mutex<Option<PrayerKey>>,
}

/// A panic while holding a lock must not brick the app: recover the guard.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl App {
    fn debug_dark_photo(&self) -> String {
        let now = self.now();
        let id = self.begin_capture(now);
        let pending = self.capture_dir().join("pending-debug.jpg");
        let black = image::RgbImage::new(320, 240);
        if let Err(e) = black.save_with_format(&pending, image::ImageFormat::Jpeg) {
            self.cancel_capture(id);
            return format!("debug darkphoto failed: {e}");
        }
        match self.submit_photo(id, &pending, false, now) {
            Some(Err(k)) => format!("debug darkphoto -> {}", Loc::ID.t(k)),
            r => format!("debug darkphoto -> {r:?}"),
        }
    }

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
        let stored = engine.settings();
        let language = stored.as_ref().map_or(Language::System, |s| s.language);
        let uzur = stored.is_ok_and(|s| s.uzur);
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
            receipt: Mutex::new(None),
            last_refresh: Mutex::new(None),
            language: Mutex::new(language),
            uzur: Mutex::new(uzur),
            lock_key: Mutex::new(None),
        })
    }

    pub fn engine(&self) -> MutexGuard<'_, Engine> {
        lock(&self.engine)
    }

    pub fn language(&self) -> Language {
        *lock(&self.language)
    }

    /// Language and clock format of every screen, notification and message (R1, R2).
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
    /// message key. The journal is written after the Engine lock is released.
    pub fn submit_photo(
        &self,
        id: i64,
        pending: &Path,
        jamak: bool,
        now: DateTime<Utc>,
    ) -> Option<Result<PrayerKey, K>> {
        if !self.finish_capture(id) {
            let _ = std::fs::remove_file(pending);
            return None;
        }
        let r = proof::submit(|| self.engine(), &self.core_cfg.photo, pending, jamak, now);
        let outcome = match &r {
            Ok((k, jpeg)) => {
                let journal = self.files.join("journal");
                let (thumb, receipt) = (self.cfg.ui.thumb_px, self.cfg.ui.receipt_px);
                let photo = proof::save_journal(pending, jpeg, &journal, *k, thumb, receipt)
                    .inspect_err(|e| log::warn!("journal save failed: {e}"))
                    .ok();
                let path = proof::journal_paths(&journal, *k).0;
                let p = prayer_name(k.prayer);
                log::info!("proof ok key={}/{p} journal={}", k.date, path.display());
                *lock(&self.receipt) = Some(Receipt {
                    key: *k,
                    at: now,
                    jamak,
                    photo,
                });
                ProofOutcome::Accepted(*k)
            }
            Err(m) => {
                let _ = std::fs::remove_file(pending);
                log::info!("proof rejected: {}", Loc::ID.t(*m));
                ProofOutcome::Rejected(*m)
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

    /// Lock-screen message about the last capture (`None`: nothing to say); see
    /// [`proof::is_error`] for how it is shown.
    pub fn proof_message(&self, now: DateTime<Utc>) -> Option<K> {
        Some(match &*lock(&self.outcome) {
            Some(ProofOutcome::Accepted(_)) => K::ProofAccepted,
            Some(ProofOutcome::Rejected(m)) => *m,
            Some(ProofOutcome::Cancelled) => K::ProofCancelled,
            None if proof::capture_timed_out(*lock(&self.capture_started), now, self.grace()) => {
                K::CameraTimedOut
            }
            None => return None,
        })
    }

    /// The accepted proof not yet shown (once): the UI opens the "Proof accepted" screen.
    pub fn take_receipt(&self) -> Option<Receipt> {
        lock(&self.receipt).take()
    }

    /// Called on every tick of a lock; `true` when it is another prayer's lock than the last
    /// one (one lock window can end straight into the next): its message and capture are
    /// cleared then, so they do not carry over.
    pub fn enter_lock(&self, key: PrayerKey) -> bool {
        let changed = lock(&self.lock_key).replace(key).is_some_and(|k| k != key);
        if changed {
            self.clear_proof_state();
        }
        changed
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
        let loc = self.loc();
        let snap = self.engine().snapshot(now);
        let mut st = match snap {
            Ok(s) => {
                let view = notification_view(&s, now, guard_active, loc);
                // The progress line moves only when the notification is posted again.
                let refresh_in = view
                    .progress
                    .map(|_| Duration::seconds(self.cfg.notification.progress_refresh_secs));
                let to = view.countdown_to;
                // The countdown's zero padding changes 10 h and 1 h before its target.
                let next_wake = to
                    .into_iter()
                    .flat_map(countdown_wakes)
                    .filter(|t| *t > now)
                    .fold(next_wake(&s, now, every), DateTime::min);
                ServiceState {
                    view,
                    next_wake,
                    refresh_in,
                    countdown_format: to.map_or("%s", |t| countdown_format(t - now)),
                    media_hold: media_hold(&s.phase, now),
                    refocus_min: Duration::seconds(self.cfg.media.refocus_min_secs),
                }
            }
            Err(e) => {
                log::warn!("service snapshot failed: {e}");
                ServiceState::fallback(now + every, loc)
            }
        };
        st.view.countdown_to = st.view.countdown_to.map(|t| self.clock.to_real(t));
        st.next_wake = self.clock.to_real(st.next_wake);
        st
    }

    /// Debug hook: applies `debug_target` to the clock (or `darkphoto`: submits a black photo
    /// through the real proof path, for the "photo too dark" state); returns the log line.
    pub fn debug_jump(&self, cmd: &str) -> String {
        if cmd == "darkphoto" {
            return self.debug_dark_photo();
        }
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

/// An accepted proof for the "Proof accepted" screen (Figma 11); in memory only.
#[derive(Debug, Clone)]
pub struct Receipt {
    pub key: PrayerKey,
    /// When the proof was accepted.
    pub at: DateTime<Utc>,
    pub jamak: bool,
    /// The photo, longest side `receipt_px`; `None` when the journal could not be written.
    pub photo: Option<image::RgbImage>,
}

/// What the status notification shows and when the tick wakes next, in device wall time.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceState {
    pub view: NotificationView,
    pub next_wake: DateTime<Utc>,
    /// Post the notification again after this (its progress line moves); `None` = no repost.
    pub refresh_in: Option<Duration>,
    /// The chronometer format (`countdown_format`): "00:%s", "0%s" or "%s".
    pub countdown_format: &'static str,
    /// Hold the audio focus so other apps' media stay paused (`view::media_hold`).
    pub media_hold: bool,
    /// The focus is asked for again at most this often while held.
    pub refocus_min: Duration,
}

impl ServiceState {
    /// No data (no `App`, store error): app name, no countdown, wake at `next_wake`.
    pub fn fallback(next_wake: DateTime<Utc>, loc: Loc) -> ServiceState {
        ServiceState {
            view: NotificationView {
                title: loc.t(K::AppName).into(),
                name: loc.t(K::AppName).into(),
                ..NotificationView::default()
            },
            next_wake,
            refresh_in: None,
            countdown_format: "%s",
            // shortcut: no data, no hold (a store error does not keep media paused).
            media_hold: false,
            refocus_min: Duration::zero(),
        }
    }

    /// For the JNI (`Tick.kt` reads them by index): `[title, text, countdownTargetMs (-1 =
    /// none), nextWakeMs, action ("" = none), name, prayerAt, countdownLabel, lockLine,
    /// progressPermille (-1 = none), progressStart, progressEnd, body, proof ("1" = the action
    /// takes the photo proof, else it opens the app), refreshInMs (-1 = none), countdownFormat,
    /// link ("1" = the collapsed view shows the action as a link), mediaHold ("1" = hold the
    /// audio focus), refocusMinMs]`.
    pub fn lines(self) -> [String; 19] {
        let ms = |t: DateTime<Utc>| t.timestamp_millis().to_string();
        let v = self.view;
        [
            v.title,
            v.text,
            v.countdown_to.map_or("-1".into(), ms),
            ms(self.next_wake),
            v.action,
            v.name,
            v.prayer_at,
            v.countdown_label,
            v.lock_line,
            v.progress.map_or("-1".into(), |p| p.to_string()),
            v.progress_start,
            v.progress_end,
            v.body,
            if v.proof { "1" } else { "" }.into(),
            self.refresh_in
                .map_or("-1".into(), |d| d.num_milliseconds().to_string()),
            self.countdown_format.into(),
            if v.link { "1" } else { "" }.into(),
            if self.media_hold { "1" } else { "" }.into(),
            self.refocus_min.num_milliseconds().to_string(),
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
    use crate::history::load_history;
    use crate::i18n::Loc;
    use crate::testsupport::{MQ_URL, MYQURAN, jakarta_app, temp_dir};
    use pray1st_core::testutil::{FakeHttp, wib};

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
    fn no_app_text_and_receipt() {
        assert_eq!(Loc::ID.t(K::NoApp), "Gagal membuka data aplikasi");
        assert_eq!(Loc::EN.t(K::NoApp), "Could not open the app data");
        let a = jakarta_app(&temp_dir("receipt"));
        assert!(a.take_receipt().is_none());
        let p = a.files.join("pending.jpg");
        std::fs::write(&p, b"x").unwrap();
        let id = a.begin_capture(wib(1, 11, 50));
        assert!(
            a.submit_photo(id, &p, false, wib(1, 11, 50))
                .unwrap()
                .is_err()
        );
        assert!(a.take_receipt().is_none()); // rejected: nothing
        let m = a.proof_message(wib(1, 11, 50)).unwrap();
        assert!(proof::is_error(m));
        assert_eq!(Loc::ID.t(m), "Foto tidak bisa dibaca. Coba foto lagi.");
        std::fs::write(&p, pray1st_core::testutil::textured_jpeg()).unwrap();
        let id = a.begin_capture(wib(1, 11, 51));
        assert!(
            a.submit_photo(id, &p, true, wib(1, 11, 51))
                .unwrap()
                .is_ok()
        );
        let r = a.take_receipt().unwrap();
        assert_eq!(r.key.prayer, pray1st_core::Prayer::Dzuhur);
        assert_eq!((r.at, r.jamak), (wib(1, 11, 51), true));
        let photo = r.photo.unwrap();
        assert!(photo.width().max(photo.height()) <= a.cfg.ui.receipt_px);
        assert!(a.take_receipt().is_none(), "shown once");
        assert_eq!(
            Loc::ID.t(K::ProofAccepted),
            "Alhamdulillah, tercatat tepat waktu."
        );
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
    fn debug_dark_photo_is_rejected_as_too_dark() {
        let a = jakarta_app(&temp_dir("dark_photo"));
        a.clock.shift(wib(1, 11, 50) - Utc::now());
        assert_eq!(
            a.debug_jump("darkphoto"),
            "debug darkphoto -> Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang."
        );
        assert_eq!(a.proof_message(a.now()), Some(K::PhotoRejected));
    }

    #[test]
    fn cancelled_photo_is_information_not_error() {
        let a = jakarta_app(&temp_dir("cancel"));
        assert_eq!(a.proof_message(wib(1, 11, 50)), None);
        let id = a.begin_capture(wib(1, 11, 50));
        a.cancel_capture(id);
        let m = a.proof_message(wib(1, 11, 50)).unwrap();
        assert!(!proof::is_error(m));
        assert_eq!(
            Loc::ID.t(m),
            "Foto dibatalkan. Ketuk “Foto bukti sholat” bila sudah siap."
        );
        assert!(proof::is_error(K::CameraTimedOut));
    }

    #[test]
    fn next_lock_drops_the_last_message() {
        let a = jakarta_app(&temp_dir("enter_lock"));
        let dzuhur = PrayerKey {
            date: wib(1, 12, 0).date_naive(),
            prayer: pray1st_core::Prayer::Dzuhur,
        };
        let ashar = PrayerKey {
            prayer: pray1st_core::Prayer::Ashar,
            ..dzuhur
        };
        assert!(!a.enter_lock(dzuhur));
        let id = a.begin_capture(wib(1, 11, 50));
        a.cancel_capture(id);
        assert!(!a.enter_lock(dzuhur));
        assert!(a.proof_message(wib(1, 11, 51)).is_some());
        assert!(a.enter_lock(ashar));
        assert_eq!(a.proof_message(wib(1, 15, 11)), None);
    }

    #[test]
    fn uzur_is_stored_and_cached() {
        let dir = temp_dir("uzur_cache");
        let a = jakarta_app(&dir);
        assert!(!a.uzur());
        a.set_uzur(true, wib(1, 9, 0)).unwrap();
        assert!(a.uzur());
        drop(a);
        let b = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 12, 0)).unwrap();
        assert!(b.uzur());
    }

    #[test]
    fn language_choice_is_stored_and_cached() {
        let dir = temp_dir("language");
        let a = jakarta_app(&dir);
        assert_eq!(a.language(), Language::System);
        a.set_language(Language::English, wib(1, 11, 40)).unwrap();
        assert_eq!(a.loc().lang, crate::i18n::Lang::En);
        drop(a);
        let b = App::new(&dir, "phone", Box::new(FakeHttp::empty()), wib(1, 12, 0)).unwrap();
        assert_eq!(b.language(), Language::English);
    }

    #[test]
    fn service_tick_converts_to_device_time() {
        let a = jakarta_app(&temp_dir("service_tick"));
        // Independent of the device language other tests set.
        a.set_language(Language::Indonesian, wib(1, 9, 0)).unwrap();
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
        // Before the lock: no progress line, so no repost.
        assert_eq!((l[9].as_str(), l[14].as_str()), ("-1", "-1"));
        // Lock active before the prayer time: progress, reposted every progress_refresh_secs.
        let st = a.service_tick(wib(1, 11, 40), true);
        assert_eq!(st.view.progress, Some(500));
        let l = st.lines();
        assert_eq!(
            l[4..10],
            [
                "Buka pengingat",
                "Dzuhur",
                "Masuk 11:45 WIB",
                "menuju waktu sholat",
                "Kunci aktif",
                "500"
            ]
        );
        assert_eq!(
            l[10..],
            [
                "11:35 · Mulai kunci",
                "11:45 · Waktu sholat",
                "Foto bukti bisa diambil saat waktu masuk.",
                "",
                "60000",
                "00:%s",
                "",
                "",
                "2000"
            ]
        );
        // From the prayer time the media hold is on until the photo proof.
        let l = a.service_tick(wib(1, 11, 50), true).lines();
        assert_eq!((l[17].as_str(), l[18].as_str()), ("1", "2000"));
        // 1 h 5 min before the lock: "01:05:00", and a wake when it turns "59:59".
        let st = a.service_tick(wib(1, 10, 30), true);
        assert_eq!(st.countdown_format, "0%s");
        assert_eq!(st.next_wake, wib(1, 10, 25)); // device time (clock 10 min ahead)
        let none = ServiceState::fallback(wib(1, 12, 0), Loc::ID).lines();
        assert_eq!(none[..3], ["Pray1st", "", "-1"]);
        assert_eq!(none[4..6], ["", "Pray1st"]);
        assert_eq!(
            (none[9].as_str(), none[13].as_str(), none[14].as_str()),
            ("-1", "", "-1")
        );
        assert_eq!(none[17], "");
        let none = ServiceState::fallback(wib(1, 12, 0), Loc::EN).lines();
        assert_eq!(none[..3], ["Pray1st", "", "-1"]);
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
}
