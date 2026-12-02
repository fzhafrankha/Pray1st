//! System notifications (Figma frame 16): lock soon, lock started, prayer time, guard off.
//! An OS notification cannot count down, so it shows clock times and the tray counts down.
//! `Notifier` decides (host-tested); `post` hands one notice to the OS on a background thread.
use std::collections::HashSet;

use chrono::{DateTime, Duration, Utc};
use pray1st_core::{LockPhase, PrayerKey, Snapshot};
use pray1st_ui::i18n::{K, Loc};
use pray1st_ui::view::snap_tz;

use crate::config::NotifyConfig;
use crate::dview::GuardStatus;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod other;
#[cfg(target_os = "macos")]
use macos as os;
#[cfg(not(target_os = "macos"))]
use other as os;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeKind {
    Soon,
    LockStarted,
    PrayerTime,
    GuardOff,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub key: Option<PrayerKey>,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermState {
    Unknown,
    Granted,
    Denied,
}

#[derive(Debug, Default)]
pub struct Notifier {
    sent: HashSet<(NoticeKind, Option<PrayerKey>)>,
    guard_was: Option<GuardStatus>,
}

impl Notifier {
    /// The notices due now, each kind once per lock; one more than `late_grace_secs` late (the
    /// computer slept through it) is dropped. No lock, no lock notice (uzur, jamak, proven).
    pub fn tick(
        &mut self,
        snap: &Snapshot,
        now: DateTime<Utc>,
        guard: GuardStatus,
        cfg: &NotifyConfig,
        loc: Loc,
    ) -> Vec<Notice> {
        let tz = snap_tz(snap);
        let clock = |t| loc.clock(t, tz);
        let grace = Duration::seconds(cfg.late_grace_secs);
        // (kind, key, due, title, body)
        let mut due: Vec<(NoticeKind, PrayerKey, DateTime<Utc>, String, String)> = Vec::new();
        match &snap.phase {
            LockPhase::Free => {
                if let Some(c) = &snap.countdown
                    && let Some(until_lock) = c.until_lock
                {
                    let lock_start = now + until_lock;
                    let name = loc.prayer(c.next.prayer);
                    let lead = (c.prayer_at - lock_start).num_minutes();
                    due.push((
                        NoticeKind::Soon,
                        c.next,
                        lock_start - Duration::minutes(cfg.before_lock_mins),
                        format!("{name} {}", clock(c.prayer_at)),
                        format!(
                            "{}\n{}",
                            loc.f(K::NotifLockStarts, &[&clock(lock_start), &lead]),
                            loc.t(K::DNotifSoonBody)
                        ),
                    ));
                }
            }
            LockPhase::Locked {
                key,
                lock_start,
                prayer_start,
                ..
            } => {
                let name = loc.prayer(key.prayer);
                due.push((
                    NoticeKind::LockStarted,
                    *key,
                    *lock_start,
                    loc.t(K::NotifLockOn).into(),
                    loc.f(K::DNotifLockBody, &[&name, &clock(*prayer_start)]),
                ));
                due.push((
                    NoticeKind::PrayerTime,
                    *key,
                    *prayer_start,
                    loc.f(K::LockAfter, &[&name]),
                    loc.t(K::DNotifPrayed).into(),
                ));
            }
        }
        let mut out = Vec::new();
        for (kind, key, at, title, body) in due {
            if now < at || self.sent.contains(&(kind, Some(key))) {
                continue;
            }
            // Late or not, it counts as handled: a stale notice never comes later.
            self.sent.insert((kind, Some(key)));
            if now - at <= grace {
                out.push(Notice {
                    kind,
                    key: Some(key),
                    title,
                    body,
                });
            }
        }
        if guard == GuardStatus::Off && self.guard_was != Some(GuardStatus::Off) {
            out.push(Notice {
                kind: NoticeKind::GuardOff,
                key: None,
                title: loc.t(K::GuardOffTitle).into(),
                body: loc.t(K::GuardInactive).into(),
            });
        }
        self.guard_was = Some(guard);
        // Only today's and yesterday's locks can still be due.
        if let Some(today) = snap.today.as_ref().map(|d| d.date) {
            let oldest = today.pred_opt().unwrap_or(today);
            self.sent
                .retain(|(_, k)| k.is_none_or(|k| k.date >= oldest));
        }
        out
    }
}

/// Shows `n` on a background thread (never under the Engine mutex, never blocking the tick).
pub fn post(n: Notice) {
    let spawned = std::thread::Builder::new()
        .name("notify".into())
        .spawn(move || {
            if std::panic::catch_unwind(|| os::post(&n)).is_err() {
                log::error!("notify: post panicked");
            }
        });
    if let Err(e) = spawned {
        log::error!("notify: no thread: {e}");
    }
}

/// Asks the OS once (macOS shows its dialog); `done` gets the answer on some thread.
pub fn request_permission(done: Box<dyn FnOnce(PermState) + Send>) {
    os::request_permission(done);
}

/// The current permission; `done` runs on some thread.
pub fn permission(done: Box<dyn FnOnce(PermState) + Send>) {
    os::permission(done);
}

/// The notification pane of the OS settings ("" where there is none to open).
pub fn settings_url() -> &'static str {
    if cfg!(target_os = "macos") {
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension"
    } else {
        ""
    }
}

/// A click on a notification calls `f` on the main thread (macOS; elsewhere never).
pub fn on_click(f: fn()) {
    os::on_click(f);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_core::Engine;
    use pray1st_core::testutil::wib;
    use pray1st_ui::testsupport::linked_engine;

    fn cfg() -> NotifyConfig {
        NotifyConfig {
            before_lock_mins: 10,
            late_grace_secs: 120,
        }
    }

    #[test]
    fn notices_fire_once_in_order() {
        let mut e = linked_engine();
        let mut n = Notifier::default();
        let at = |h, m, e: &mut Engine, n: &mut Notifier| {
            n.tick(
                &e.snapshot(wib(1, h, m)).unwrap(),
                wib(1, h, m),
                GuardStatus::Active,
                &cfg(),
                Loc::ID,
            )
        };
        assert!(at(11, 20, &mut e, &mut n).is_empty());
        let s = at(11, 25, &mut e, &mut n);
        assert_eq!(s[0].kind, NoticeKind::Soon);
        assert_eq!(s[0].title, "Dzuhur 11:45");
        assert_eq!(
            s[0].body,
            "Kunci mulai 11:35 (10 mnt sebelum)\nAmbil jeda sebelum waktu sholat."
        );
        assert!(at(11, 26, &mut e, &mut n).is_empty());
        let l = at(11, 35, &mut e, &mut n);
        assert_eq!(l.len(), 1);
        assert_eq!(
            (l[0].kind, l[0].title.as_str(), l[0].body.as_str()),
            (
                NoticeKind::LockStarted,
                "Kunci aktif",
                "Dzuhur masuk 11:45. Tombol bisa ditekan saat waktu masuk."
            )
        );
        assert!(at(11, 40, &mut e, &mut n).is_empty());
        let p = at(11, 45, &mut e, &mut n);
        assert_eq!(
            (p[0].kind, p[0].title.as_str(), p[0].body.as_str()),
            (
                NoticeKind::PrayerTime,
                "Waktunya Dzuhur",
                "Klik untuk menekan “Saya sudah sholat”"
            )
        );
        assert!(at(11, 46, &mut e, &mut n).is_empty());
    }

    #[test]
    fn late_notices_are_dropped() {
        let mut e = linked_engine();
        let mut n = Notifier::default();
        // Awake at 13:00: Soon/LockStarted/PrayerTime of Dzuhur are all stale.
        let s = e.snapshot(wib(1, 13, 0)).unwrap();
        assert!(
            n.tick(&s, wib(1, 13, 0), GuardStatus::Active, &cfg(), Loc::ID)
                .is_empty()
        );
        // ...and never come later either.
        let s = e.snapshot(wib(1, 13, 1)).unwrap();
        assert!(
            n.tick(&s, wib(1, 13, 1), GuardStatus::Active, &cfg(), Loc::ID)
                .is_empty()
        );
    }

    #[test]
    fn no_lock_notice_in_uzur() {
        let mut e = linked_engine();
        e.set_uzur(true, wib(1, 9, 0)).unwrap();
        let mut n = Notifier::default();
        for (h, m) in [(11, 25), (11, 35), (11, 45)] {
            let s = e.snapshot(wib(1, h, m)).unwrap();
            assert!(
                n.tick(&s, wib(1, h, m), GuardStatus::Active, &cfg(), Loc::ID)
                    .is_empty()
            );
        }
    }

    #[test]
    fn guard_off_notice_once() {
        let mut e = linked_engine();
        let mut n = Notifier::default();
        let s = e.snapshot(wib(1, 9, 0)).unwrap();
        assert!(
            n.tick(&s, wib(1, 9, 0), GuardStatus::Active, &cfg(), Loc::ID)
                .is_empty()
        );
        let g = n.tick(&s, wib(1, 9, 0), GuardStatus::Off, &cfg(), Loc::ID);
        assert_eq!(g[0].kind, NoticeKind::GuardOff);
        assert_eq!(
            g[0].body,
            "Penjaga kunci mati — buka aplikasi untuk mengaktifkan"
        );
        assert!(
            n.tick(&s, wib(1, 9, 1), GuardStatus::Off, &cfg(), Loc::ID)
                .is_empty()
        );
    }
}
