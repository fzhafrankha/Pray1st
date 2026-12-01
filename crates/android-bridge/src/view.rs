//! Screen routing and the lock-screen view model (pure, host-testable).
use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;
use prayer_core::model::Source;
use prayer_core::{Countdown, LockPhase, Prayer, Snapshot};

use crate::i18n::{K, Loc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Lock,
    Settings,
    History,
    Onboarding,
}

/// `Locked` always shows the lock screen; a lock screen asked for while `Free` falls back home.
pub fn screen_for(phase: &LockPhase, requested: Screen) -> Screen {
    match (phase, requested) {
        (LockPhase::Locked { .. }, _) => Screen::Lock,
        (LockPhase::Free, Screen::Lock) => Screen::Home,
        (LockPhase::Free, s) => s,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackAction {
    /// Swallow Back (the lock screen cannot be left).
    Consume,
    GoHome,
    /// Let the Activity close.
    Default,
}

pub fn back_action(s: Screen) -> BackAction {
    match s {
        Screen::Lock => BackAction::Consume,
        Screen::Home => BackAction::Default,
        _ => BackAction::GoHome,
    }
}

/// Stable Indonesian prayer name for file names and logs (screens use `Loc::prayer`).
pub fn prayer_name(p: Prayer) -> &'static str {
    Loc::ID.prayer(p)
}

/// Clock zone of the region's schedule (UTC when there is none).
fn snap_tz(snap: &Snapshot) -> Tz {
    snap.today.as_ref().map_or(Tz::UTC, |d| d.tz)
}

/// Minutes between lock start and the prayer time.
fn lead_mins(c: &Countdown, until_lock: Duration) -> i64 {
    (c.until_prayer - until_lock).num_minutes()
}

/// "HH:MM:SS"; negative -> "00:00:00".
pub fn hms(d: Duration) -> String {
    let s = d.num_seconds().max(0);
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LockView {
    pub title: String,
    pub subtitle: String,
    pub proof_enabled: bool,
    pub jamak_label: Option<String>,
}

/// `None` while `Free`.
pub fn lock_view(snap: &Snapshot, now: DateTime<Utc>, loc: Loc) -> Option<LockView> {
    let LockPhase::Locked {
        key,
        prayer_start,
        proof_open,
        ..
    } = &snap.phase
    else {
        return None;
    };
    let name = loc.prayer(key.prayer);
    let at = loc.clock(*prayer_start, snap_tz(snap));
    // Ruling P8: "Menjelang" until the prayer time has come.
    let (title, subtitle) = if now < *prayer_start {
        (
            loc.f(K::LockBefore, &[&name]),
            loc.f(K::LockSubBefore, &[&at, &hms(*prayer_start - now)]),
        )
    } else {
        let ago = (now - *prayer_start).num_minutes();
        (
            loc.f(K::LockAfter, &[&name]),
            loc.f(K::LockSubAfter, &[&at, &ago]),
        )
    };
    let jamak_label = match key.prayer {
        Prayer::Dzuhur => Some(loc.f(K::JamakWith, &[&loc.prayer(Prayer::Ashar)])),
        Prayer::Maghrib => Some(loc.f(K::JamakWith, &[&loc.prayer(Prayer::Isya)])),
        _ => None,
    };
    Some(LockView {
        title,
        subtitle,
        proof_enabled: *proof_open,
        jamak_label,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct HomeView {
    pub region: String,
    pub source: String,
    /// (name, clock time, is the next prayer)
    pub times: Vec<(String, String, bool)>,
    pub next_line: String,
    pub lock_line: String,
    pub phase_line: String,
}

/// `_now` is unused: the snapshot's countdown durations are already relative to it.
pub fn home_view(snap: &Snapshot, _now: DateTime<Utc>, loc: Loc) -> HomeView {
    let phase_line = match &snap.phase {
        LockPhase::Free => loc.t(K::PhaseFree).to_string(),
        LockPhase::Locked { key, .. } => loc.f(K::PhaseLocked, &[&loc.prayer(key.prayer)]),
    };
    let Some(region) = &snap.region else {
        return HomeView {
            region: loc.t(K::WaitingLocation).into(),
            source: String::new(),
            times: Vec::new(),
            next_line: loc.t(K::AllowLocation).into(),
            lock_line: String::new(),
            phase_line,
        };
    };
    let region_text = match &region.kabkota {
        Some(k) => k.lokasi.clone(),
        None => format!("{} ({})", region.country, region.tz),
    };
    let Some(day) = &snap.today else {
        return HomeView {
            region: region_text,
            source: String::new(),
            times: Vec::new(),
            next_line: String::new(),
            lock_line: String::new(),
            phase_line,
        };
    };
    let source = loc.t(match day.source {
        Source::MyQuran => K::SourceMyQuran,
        Source::Aladhan => K::SourceAladhan,
        Source::Offline => K::SourceOffline,
    });
    let next = snap
        .countdown
        .as_ref()
        .filter(|c| c.next.date == day.date)
        .map(|c| c.next.prayer);
    let times = Prayer::ALL
        .iter()
        .map(|&p| {
            (
                loc.prayer(p).to_string(),
                loc.clock(day.time(p), day.tz),
                next == Some(p),
            )
        })
        .collect();
    let (next_line, lock_line) = match &snap.countdown {
        None => (String::new(), String::new()),
        Some(c) => {
            let next_line = loc.f(
                K::NextLine,
                &[
                    &loc.prayer(c.next.prayer),
                    &loc.clock(c.prayer_at, day.tz),
                    &hms(c.until_prayer),
                ],
            );
            let lock_line = match (&snap.phase, c.until_lock) {
                (LockPhase::Locked { .. }, _) => String::new(),
                (_, Some(l)) => loc.f(K::LockLine, &[&hms(l), &lead_mins(c, l)]),
                (_, None) => loc.t(K::NoLock).into(),
            };
            (next_line, lock_line)
        }
    };
    HomeView {
        region: region_text,
        source: source.into(),
        times,
        next_line,
        lock_line,
        phase_line,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotificationView {
    pub title: String,
    pub text: String,
    /// The system chronometer counts down to this instant (bridge time); `None` = no countdown.
    pub countdown_to: Option<DateTime<Utc>>,
}

/// The status notification. `guard_active == false` (the
/// AccessibilityService is not running) replaces the text with a warning.
pub fn notification_view(
    snap: &Snapshot,
    now: DateTime<Utc>,
    guard_active: bool,
    loc: Loc,
) -> NotificationView {
    let tz = snap_tz(snap);
    let (title, text, countdown_to) = match (&snap.phase, &snap.countdown) {
        // No region means no windows, so the phase is Free.
        _ if snap.region.is_none() => (
            loc.t(K::NotifWaitingTitle).to_string(),
            loc.t(K::NotifWaitingText).to_string(),
            None,
        ),
        (
            LockPhase::Locked {
                key, prayer_start, ..
            },
            _,
        ) if now < *prayer_start => (
            loc.f(
                K::NotifLockActive,
                &[&loc.prayer(key.prayer), &loc.clock(*prayer_start, tz)],
            ),
            loc.t(K::NotifProofLater).to_string(),
            Some(*prayer_start),
        ),
        (LockPhase::Locked { .. }, _) => (
            lock_view(snap, now, loc).map_or_else(String::new, |v| v.title),
            loc.t(K::NotifTapProof).to_string(),
            None,
        ),
        (LockPhase::Free, Some(c)) => {
            let title = format!(
                "{} {}",
                loc.prayer(c.next.prayer),
                loc.clock(c.prayer_at, tz)
            );
            match c.until_lock {
                Some(l) => (
                    title,
                    loc.f(
                        K::NotifLockStarts,
                        &[&loc.clock(now + l, tz), &lead_mins(c, l)],
                    ),
                    Some(now + l),
                ),
                None => (title, loc.t(K::NoLock).to_string(), Some(c.prayer_at)),
            }
        }
        (LockPhase::Free, None) => (loc.t(K::AppName).to_string(), String::new(), None),
    };
    NotificationView {
        title,
        text: if guard_active {
            text
        } else {
            loc.t(K::GuardInactive).into()
        },
        countdown_to,
    }
}

/// When the service must next wake (alarm): the next lock start, prayer time or lock end,
/// or the periodic schedule refresh, whichever is first. Always after `now`.
pub fn next_wake(snap: &Snapshot, now: DateTime<Utc>, refresh_every: Duration) -> DateTime<Utc> {
    let c = snap.countdown.as_ref();
    let lock_end = match &snap.phase {
        LockPhase::Locked { end, .. } => Some(*end),
        LockPhase::Free => None,
    };
    [
        c.and_then(|c| c.until_lock).map(|l| now + l),
        c.map(|c| c.prayer_at),
        lock_end,
    ]
    .into_iter()
    .flatten()
    .filter(|t| *t > now)
    .fold(now + refresh_every, DateTime::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::testsupport::{phone_engine, phone_engine_with_makkah};
    use chrono::TimeZone;
    use prayer_core::testutil::{FakeHttp, wib};
    use prayer_core::{Config, DeviceIdentity, DeviceKind, Engine, Store};

    /// 12-hour English (R2 in both formats across the language tests).
    const EN12: Loc = Loc {
        lang: Lang::En,
        h24: false,
    };

    fn no_location_engine() -> Engine {
        Engine::new(
            Config::embedded(),
            Store::open_in_memory().unwrap(),
            Box::new(FakeHttp::empty()),
            DeviceIdentity {
                id: "phone".into(),
                kind: DeviceKind::Primary,
            },
        )
    }

    #[test]
    fn lock_view_before_prayer_time() {
        let mut e = phone_engine();
        let t = wib(1, 11, 40);
        let snap = e.snapshot(t).unwrap();
        for (loc, title, sub, jamak) in [
            (
                Loc::ID,
                "Menjelang Dzuhur", // ruling P8
                "masuk 11:45 — dalam 00:05:00",
                "Sekalian jamak Ashar",
            ),
            (
                EN12,
                "Dhuhr is near",
                "starts 11:45 AM — in 00:05:00",
                "Also pray Asr (jamak)",
            ),
        ] {
            let v = lock_view(&snap, t, loc).unwrap();
            assert_eq!(v.title, title);
            assert_eq!(v.subtitle, sub);
            assert!(!v.proof_enabled);
            assert_eq!(v.jamak_label.as_deref(), Some(jamak));
        }
    }

    #[test]
    fn lock_view_after_prayer_time() {
        let mut e = phone_engine();
        let t = wib(1, 11, 47);
        let snap = e.snapshot(t).unwrap();
        for (loc, title, sub) in [
            (Loc::ID, "Waktunya Dzuhur", "masuk 11:45 (2 mnt lalu)"),
            (Loc::EN, "Time for Dhuhr", "started 11:45 (2 min ago)"),
        ] {
            let v = lock_view(&snap, t, loc).unwrap();
            assert_eq!((v.title.as_str(), v.subtitle.as_str()), (title, sub));
            assert!(v.proof_enabled);
        }
    }

    #[test]
    fn jamak_only_on_dzuhur_or_maghrib() {
        let mut e = phone_engine();
        let t = wib(1, 15, 15); // Ashar aktif
        assert_eq!(
            lock_view(&e.snapshot(t).unwrap(), t, Loc::ID)
                .unwrap()
                .jamak_label,
            None
        );
        let t = wib(1, 18, 5); // Maghrib aktif
        let snap = e.snapshot(t).unwrap();
        for (loc, label) in [
            (Loc::ID, "Sekalian jamak Isya"),
            (Loc::EN, "Also pray Isha (jamak)"),
        ] {
            assert_eq!(
                lock_view(&snap, t, loc).unwrap().jamak_label.as_deref(),
                Some(label)
            );
        }
    }

    #[test]
    fn free_has_no_lock_view_and_locked_forces_lock_screen() {
        let mut e = phone_engine();
        let free = e.snapshot(wib(1, 11, 0)).unwrap();
        assert!(lock_view(&free, wib(1, 11, 0), Loc::ID).is_none());
        assert_eq!(screen_for(&free.phase, Screen::Lock), Screen::Home);
        assert_eq!(screen_for(&free.phase, Screen::History), Screen::History);
        let locked = e.snapshot(wib(1, 11, 40)).unwrap();
        assert_eq!(screen_for(&locked.phase, Screen::Settings), Screen::Lock);
        assert_eq!(back_action(Screen::Lock), BackAction::Consume);
        assert_eq!(back_action(Screen::Home), BackAction::Default);
        assert_eq!(back_action(Screen::History), BackAction::GoHome);
    }

    #[test]
    fn names_and_clock_texts() {
        let names = Prayer::ALL.map(prayer_name);
        assert_eq!(names, ["Subuh", "Dzuhur", "Ashar", "Maghrib", "Isya"]);
        assert_eq!(hms(Duration::seconds(3 * 3600 + 61)), "03:01:01");
        assert_eq!(hms(Duration::seconds(-5)), "00:00:00");
    }

    #[test]
    fn home_before_dzuhur() {
        let mut e = phone_engine();
        let t = wib(1, 11, 21);
        let snap = e.snapshot(t).unwrap();
        for (loc, source, next, lock, phase, row) in [
            (
                Loc::ID,
                "Kemenag (myquran)",
                "Dzuhur 11:45 — dalam 00:24:00",
                "Kunci mulai — dalam 00:14:00 (10 mnt sebelum)",
                "Tidak terkunci",
                ("Dzuhur", "11:45"),
            ),
            (
                EN12,
                "Kemenag (myquran)",
                "Dhuhr 11:45 AM — in 00:24:00",
                "Lock starts — in 00:14:00 (10 min before)",
                "Not locked",
                ("Dhuhr", "11:45 AM"),
            ),
        ] {
            let v = home_view(&snap, t, loc);
            assert_eq!(v.region, "KOTA JAKARTA");
            assert_eq!(v.source, source);
            assert_eq!(v.next_line, next);
            assert_eq!(v.lock_line, lock);
            assert_eq!(v.phase_line, phase);
            assert_eq!(v.times[1], (row.0.into(), row.1.into(), true));
        }
        let v = home_view(&snap, t, EN12);
        assert_eq!(v.times[4], ("Isha".into(), "7:13 PM".into(), false));
    }

    #[test]
    fn home_while_locked() {
        let mut e = phone_engine();
        let t = wib(1, 11, 40);
        let snap = e.snapshot(t).unwrap();
        for (loc, phase) in [(Loc::ID, "Terkunci — Dzuhur"), (Loc::EN, "Locked — Dhuhr")] {
            let v = home_view(&snap, t, loc);
            assert_eq!(v.phase_line, phase);
            assert_eq!(v.lock_line, "");
        }
    }

    #[test]
    fn home_uzur_says_no_lock() {
        let mut e = phone_engine();
        e.set_uzur(true, wib(1, 9, 0)).unwrap();
        let t = wib(1, 11, 21);
        let snap = e.snapshot(t).unwrap();
        for (loc, line) in [
            (
                Loc::ID,
                "Tidak dikunci (uzur, jamak, atau sudah dibuktikan)",
            ),
            (Loc::EN, "No lock (uzur, jamak, or already proven)"),
        ] {
            assert_eq!(home_view(&snap, t, loc).lock_line, line);
        }
    }

    #[test]
    fn home_times_use_region_tz() {
        let mut e = phone_engine_with_makkah();
        let t = chrono::Utc.with_ymd_and_hms(2026, 12, 1, 6, 0, 0).unwrap();
        let v = home_view(&e.snapshot(t).unwrap(), t, Loc::ID);
        assert_eq!(v.times[1].1, "12:10"); // Riyadh clock, not WIB/UTC
        assert_eq!(v.source, "Aladhan");
        assert_eq!(v.region, "SA (Asia/Riyadh)");
    }

    #[test]
    fn home_without_location() {
        let mut e = no_location_engine();
        let snap = e.snapshot(wib(1, 9, 0)).unwrap();
        for (loc, region, next) in [
            (
                Loc::ID,
                "Menunggu lokasi…",
                "Izinkan lokasi agar jadwal muncul.",
            ),
            (
                Loc::EN,
                "Waiting for location…",
                "Allow location so the schedule appears.",
            ),
        ] {
            let v = home_view(&snap, wib(1, 9, 0), loc);
            assert_eq!((v.region.as_str(), v.next_line.as_str()), (region, next));
            assert!(v.times.is_empty());
        }
    }

    #[test]
    fn home_offline_source_and_missing_schedule() {
        let mut e = no_location_engine();
        e.set_location(-6.2088, 106.8456, wib(1, 0, 0)).unwrap();
        let t = wib(1, 11, 21);
        let mut snap = e.snapshot(t).unwrap();
        assert_eq!(home_view(&snap, t, Loc::ID).source, "Hitungan offline");
        assert_eq!(home_view(&snap, t, Loc::EN).source, "Offline calculation");
        snap.today = None;
        let v = home_view(&snap, t, Loc::ID);
        assert!(v.times.is_empty() && v.source.is_empty() && v.next_line.is_empty());
        assert!(!v.region.is_empty());
    }

    #[test]
    fn notification_before_lock() {
        let mut e = phone_engine();
        let t = wib(1, 11, 21);
        let snap = e.snapshot(t).unwrap();
        for (loc, title, text) in [
            (
                Loc::ID,
                "Dzuhur 11:45",
                "Kunci mulai 11:35 (10 mnt sebelum)",
            ),
            (
                EN12,
                "Dhuhr 11:45 AM",
                "Lock starts 11:35 AM (10 min before)",
            ),
        ] {
            let n = notification_view(&snap, t, true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), (title, text));
            assert_eq!(n.countdown_to, Some(wib(1, 11, 35)));
        }
    }

    #[test]
    fn notification_locked_before_and_after_prayer() {
        let mut e = phone_engine();
        let before = e.snapshot(wib(1, 11, 40)).unwrap();
        let after = e.snapshot(wib(1, 11, 50)).unwrap();
        for (loc, t1, x1, t2, x2) in [
            (
                Loc::ID,
                "Kunci aktif — Dzuhur 11:45",
                "Foto bukti bisa diambil saat waktu masuk",
                "Waktunya Dzuhur",
                "Ketuk untuk foto bukti sholat",
            ),
            (
                EN12,
                "Lock active — Dhuhr 11:45 AM",
                "The photo proof can be taken once the prayer time begins",
                "Time for Dhuhr",
                "Tap to take the prayer photo proof",
            ),
        ] {
            let n = notification_view(&before, wib(1, 11, 40), true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), (t1, x1));
            assert_eq!(n.countdown_to, Some(wib(1, 11, 45)));
            let n = notification_view(&after, wib(1, 11, 50), true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), (t2, x2));
            assert_eq!(n.countdown_to, None);
        }
    }

    #[test]
    fn notification_warns_when_guard_inactive() {
        let mut e = phone_engine();
        let t = wib(1, 11, 21);
        let snap = e.snapshot(t).unwrap();
        assert_eq!(
            notification_view(&snap, t, false, Loc::ID).text,
            "Penjaga kunci mati — buka aplikasi untuk mengaktifkan"
        );
        assert_eq!(
            notification_view(&snap, t, false, Loc::EN).text,
            "Lock guard is off — open the app to turn it on"
        );
    }

    #[test]
    fn notification_without_lock_or_location() {
        let mut e = phone_engine();
        e.set_uzur(true, wib(1, 9, 0)).unwrap();
        let t = wib(1, 11, 21);
        let uzur = e.snapshot(t).unwrap();
        let nowhere = no_location_engine().snapshot(t).unwrap();
        let mut no_countdown = phone_engine().snapshot(t).unwrap();
        no_countdown.countdown = None;
        for (loc, uzur_text, wait, fallback) in [
            (
                Loc::ID,
                (
                    "Dzuhur 11:45",
                    "Tidak dikunci (uzur, jamak, atau sudah dibuktikan)",
                ),
                ("Menunggu lokasi", "Izinkan lokasi agar jadwal muncul"),
                "Pengingat Sholat",
            ),
            (
                Loc::EN,
                ("Dhuhr 11:45", "No lock (uzur, jamak, or already proven)"),
                (
                    "Waiting for location",
                    "Allow location so the schedule appears",
                ),
                "Prayer Reminder",
            ),
        ] {
            let n = notification_view(&uzur, t, true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), uzur_text);
            assert_eq!(n.countdown_to, Some(wib(1, 11, 45)));
            let n = notification_view(&nowhere, t, true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), wait);
            assert_eq!(n.countdown_to, None);
            let n = notification_view(&no_countdown, t, true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), (fallback, ""));
        }
    }

    #[test]
    fn next_wake_points() {
        let mut e = phone_engine();
        let h = chrono::Duration::minutes(60);
        let mut w = |t| next_wake(&e.snapshot(t).unwrap(), t, h);
        assert_eq!(w(wib(1, 11, 21)), wib(1, 11, 35)); // kunci mulai
        assert_eq!(w(wib(1, 11, 40)), wib(1, 11, 45)); // waktu masuk
        assert_eq!(w(wib(1, 11, 50)), wib(1, 12, 50)); // refresh per jam lebih dulu dari akhir 15:10
        assert_eq!(w(wib(1, 23, 30)), wib(2, 0, 30)); // malam: refresh sebelum kunci Subuh 03:56
        assert!(w(wib(1, 11, 35)) > wib(1, 11, 35));
        assert_eq!(w(wib(1, 15, 0)), wib(1, 15, 10)); // akhir kunci Dzuhur = Ashar masuk 15:10
    }
}
