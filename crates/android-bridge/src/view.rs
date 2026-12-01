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
    GoTo(Screen),
    /// Let the Activity close.
    Default,
}

/// `opened_from`: the screen App permissions was opened from (Home banner or Settings row);
/// Back returns there.
pub fn back_action(s: Screen, opened_from: Screen) -> BackAction {
    match s {
        Screen::Lock => BackAction::Consume,
        Screen::Home => BackAction::Default,
        Screen::Onboarding if opened_from == Screen::Settings => BackAction::GoTo(Screen::Settings),
        _ => BackAction::GoTo(Screen::Home),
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

/// Whole seconds of `d`, at least 0 (the Slint countdowns take seconds).
fn secs(d: Duration) -> i64 {
    d.num_seconds().max(0)
}

/// Screen-reader text of a countdown ("0 jam 57 menit lagi"): per minute, so it does not chatter.
fn countdown_a11y(loc: Loc, s: i64) -> String {
    loc.f(K::CountdownA11y, &[&(s / 3600), &(s / 60 % 60)])
}

#[derive(Debug, Clone, PartialEq)]
pub struct LockView {
    pub title: String,
    /// Before the prayer time the countdown `until_start_s` follows it on screen.
    pub subtitle: String,
    /// Seconds until the prayer time; `None` once it has come.
    pub until_start_s: Option<i64>,
    /// Screen-reader text of `until_start_s` ("" once the prayer time has come).
    pub until_start_a11y: String,
    pub proof_enabled: bool,
    /// Label of the waiting (not yet tappable) photo button.
    pub proof_opens_at: String,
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
    let (title, subtitle, until_start_s) = if now < *prayer_start {
        (
            loc.f(K::LockBefore, &[&name]),
            loc.f(K::LockSubBefore, &[&at]),
            Some(secs(*prayer_start - now)),
        )
    } else {
        let ago = (now - *prayer_start).num_minutes();
        (
            loc.f(K::LockAfter, &[&name]),
            loc.f(K::LockSubAfter, &[&at, &ago]),
            None,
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
        until_start_s,
        until_start_a11y: until_start_s.map_or_else(String::new, |s| countdown_a11y(loc, s)),
        proof_enabled: *proof_open,
        proof_opens_at: loc.f(K::ProofOpensAt, &[&at]),
        jamak_label,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeState {
    NoLocation,
    Loading,
    Ready,
}

/// The status badge on Home.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Free,
    /// Free, and the lock starts within `soon`.
    Soon,
    Locked,
    Uzur,
    /// Free, and this prayer will not lock (jamak or already proven).
    NoLock,
}

/// One prayer on the day line.
#[derive(Debug, Clone, PartialEq)]
pub struct DayRow {
    pub name: String,
    pub time: String,
    pub passed: bool,
    pub next: bool,
    /// Screen-reader label: "Maghrib 17:33, berikutnya".
    pub a11y: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HomeView {
    pub state: HomeState,
    /// "KOTA JAKARTA · Kemenag (myquran)".
    pub place: String,
    /// "Berikutnya · Maghrib 17:33" ("" without a countdown).
    pub next_line: String,
    pub countdown_s: Option<i64>,
    /// Changes once a minute, not every second (screen readers).
    pub countdown_a11y: String,
    /// "Kunci mulai 17:23 · dalam" (then `lock_in_s`), the no-lock text, or "" while locked.
    pub lock_line: String,
    pub lock_in_s: Option<i64>,
    /// Screen-reader text of `lock_in_s` ("" without it).
    pub lock_in_a11y: String,
    pub phase: Phase,
    pub phase_label: String,
    pub rows: Vec<DayRow>,
    /// The "now" line sits above `rows[now_index]` (`rows.len()`: below the last).
    pub now_index: usize,
}

/// `soon`: from this long before the lock start, Home marks it ([`Phase::Soon`]).
pub fn home_view(
    snap: &Snapshot,
    now: DateTime<Utc>,
    uzur: bool,
    soon: Duration,
    loc: Loc,
) -> HomeView {
    let until_lock = snap.countdown.as_ref().and_then(|c| c.until_lock);
    let phase = match (&snap.phase, until_lock) {
        (LockPhase::Locked { .. }, _) => Phase::Locked,
        _ if uzur => Phase::Uzur,
        (_, Some(l)) if l <= soon => Phase::Soon,
        (_, Some(_)) => Phase::Free,
        (_, None) if snap.countdown.is_some() => Phase::NoLock,
        (_, None) => Phase::Free,
    };
    let phase_label = loc.t(match phase {
        Phase::Locked => K::PhaseLockedShort,
        Phase::Uzur => K::Uzur,
        _ => K::PhaseFreeShort,
    });
    let mut v = HomeView {
        state: HomeState::NoLocation,
        place: String::new(),
        next_line: String::new(),
        countdown_s: None,
        countdown_a11y: String::new(),
        lock_line: String::new(),
        lock_in_s: None,
        lock_in_a11y: String::new(),
        phase,
        phase_label: phase_label.into(),
        rows: Vec::new(),
        now_index: 0,
    };
    let Some(region) = &snap.region else {
        return v;
    };
    v.place = match &region.kabkota {
        Some(k) => k.lokasi.clone(),
        None => format!("{} ({})", region.country, region.tz),
    };
    let Some(day) = &snap.today else {
        v.state = HomeState::Loading;
        return v;
    };
    v.state = HomeState::Ready;
    let source = loc.t(match day.source {
        Source::MyQuran => K::SourceMyQuran,
        Source::Aladhan => K::SourceAladhan,
        Source::Offline => K::SourceOffline,
    });
    v.place = format!("{} · {source}", v.place);
    let next = snap
        .countdown
        .as_ref()
        .filter(|c| c.next.date == day.date)
        .map(|c| c.next.prayer);
    v.rows = Prayer::ALL
        .iter()
        .map(|&p| {
            let (name, time) = (loc.prayer(p), loc.clock(day.time(p), day.tz));
            let (passed, next) = (day.time(p) <= now, next == Some(p));
            let a11y = match (next, passed) {
                (true, _) => format!("{name} {time}, {}", loc.t(K::RowNext)),
                (_, true) => format!("{name} {time}, {}", loc.t(K::RowPassed)),
                _ => format!("{name} {time}"),
            };
            DayRow {
                name: name.into(),
                time,
                passed,
                next,
                a11y,
            }
        })
        .collect();
    v.now_index = v.rows.iter().filter(|r| r.passed).count();
    if let Some(c) = &snap.countdown {
        let name = loc.prayer(c.next.prayer);
        let at = loc.clock(c.prayer_at, day.tz);
        v.next_line = if c.next.date == day.date {
            format!("{} · {name} {at}", loc.t(K::NextLabel))
        } else {
            format!(
                "{} · {name} {} {at}",
                loc.t(K::NextLabel),
                loc.t(K::Tomorrow)
            )
        };
        let s = secs(c.until_prayer);
        v.countdown_s = Some(s);
        v.countdown_a11y = countdown_a11y(loc, s);
        match (&snap.phase, c.until_lock) {
            (LockPhase::Locked { .. }, _) => {}
            (_, Some(l)) => {
                v.lock_line = loc.f(K::LockStartsAt, &[&loc.clock(now + l, day.tz)]);
                v.lock_in_s = Some(secs(l));
                v.lock_in_a11y = countdown_a11y(loc, secs(l));
            }
            (_, None) => v.lock_line = loc.t(K::NoLock).into(),
        }
    }
    v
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
        for (loc, title, sub, opens, jamak, a11y) in [
            (
                Loc::ID,
                "Menjelang Dzuhur", // ruling P8
                "masuk 11:45 — dalam",
                "Bisa difoto mulai 11:45",
                "Sekalian jamak Ashar",
                "0 jam 5 menit lagi",
            ),
            (
                EN12,
                "Dhuhr is near",
                "starts 11:45 AM — in",
                "Photo opens at 11:45 AM",
                "Also pray Asr (jamak)",
                "0 h 5 min left",
            ),
        ] {
            let v = lock_view(&snap, t, loc).unwrap();
            assert_eq!(v.title, title);
            assert_eq!(v.subtitle, sub);
            assert_eq!(v.until_start_s, Some(300));
            assert_eq!(v.until_start_a11y, a11y);
            assert_eq!(v.proof_opens_at, opens);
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
            (Loc::ID, "Waktunya Dzuhur", "masuk 11:45 · 2 mnt lalu"),
            (Loc::EN, "Time for Dhuhr", "started 11:45 · 2 min ago"),
        ] {
            let v = lock_view(&snap, t, loc).unwrap();
            assert_eq!((v.title.as_str(), v.subtitle.as_str()), (title, sub));
            assert_eq!(v.until_start_s, None);
            assert_eq!(v.until_start_a11y, "");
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
        let home = Screen::Home;
        assert_eq!(back_action(Screen::Lock, home), BackAction::Consume);
        assert_eq!(back_action(Screen::Home, home), BackAction::Default);
        assert_eq!(back_action(Screen::History, home), BackAction::GoTo(home));
        assert_eq!(back_action(Screen::Settings, home), BackAction::GoTo(home));
    }

    #[test]
    fn permissions_go_back_where_they_were_opened() {
        let (o, s) = (Screen::Onboarding, Screen::Settings);
        assert_eq!(back_action(o, s), BackAction::GoTo(s));
        assert_eq!(back_action(o, Screen::Home), BackAction::GoTo(Screen::Home));
    }

    #[test]
    fn names_and_clock_texts() {
        let names = Prayer::ALL.map(prayer_name);
        assert_eq!(names, ["Subuh", "Dzuhur", "Ashar", "Maghrib", "Isya"]);
    }

    /// Home lock-soon threshold of the tests (config `ui.lock_soon_mins`).
    const SOON: Duration = Duration::minutes(10);

    #[test]
    fn home_before_dzuhur() {
        let mut e = phone_engine();
        let t = wib(1, 11, 21);
        let snap = e.snapshot(t).unwrap();
        for (loc, next, a11y, lock, lock_a11y, phase, row, subuh) in [
            (
                Loc::ID,
                "Berikutnya · Dzuhur 11:45",
                "0 jam 24 menit lagi",
                "Kunci mulai 11:35 · dalam",
                "0 jam 14 menit lagi",
                "Bebas",
                ("Dzuhur", "11:45", "Dzuhur 11:45, berikutnya"),
                "Subuh 04:06, sudah lewat",
            ),
            (
                EN12,
                "Next · Dhuhr 11:45 AM",
                "0 h 24 min left",
                "Lock starts 11:35 AM · in",
                "0 h 14 min left",
                "Free",
                ("Dhuhr", "11:45 AM", "Dhuhr 11:45 AM, next"),
                "Fajr 4:06 AM, passed",
            ),
        ] {
            let v = home_view(&snap, t, false, SOON, loc);
            assert_eq!(v.state, HomeState::Ready);
            assert_eq!(v.place, "KOTA JAKARTA · Kemenag (myquran)");
            assert_eq!(v.next_line, next);
            assert_eq!(v.countdown_s, Some(24 * 60));
            assert_eq!(v.countdown_a11y, a11y);
            assert_eq!(v.lock_line, lock);
            assert_eq!(v.lock_in_s, Some(14 * 60));
            assert_eq!(v.lock_in_a11y, lock_a11y);
            assert_eq!((v.phase, v.phase_label.as_str()), (Phase::Free, phase));
            let r = &v.rows[1];
            assert_eq!((r.name.as_str(), r.time.as_str(), r.a11y.as_str()), row);
            assert!(r.next && !r.passed);
            assert!(v.rows[0].passed && !v.rows[0].next);
            assert_eq!(v.rows[0].a11y, subuh);
            assert_eq!(v.now_index, 1);
        }
        let v = home_view(&snap, t, false, SOON, EN12);
        assert_eq!(
            (v.rows[4].name.as_str(), v.rows[4].time.as_str()),
            ("Isha", "7:13 PM")
        );
        assert_eq!(v.rows[4].a11y, "Isha 7:13 PM");
    }

    #[test]
    fn home_marks_lock_soon() {
        let mut e = phone_engine();
        let t = wib(1, 11, 25);
        let snap = e.snapshot(t).unwrap();
        let v = home_view(&snap, t, false, SOON, Loc::ID);
        assert_eq!((v.phase, v.phase_label.as_str()), (Phase::Soon, "Bebas"));
        assert_eq!(v.lock_in_s, Some(10 * 60));
        let v = home_view(&snap, t, false, Duration::minutes(5), Loc::ID);
        assert_eq!(v.phase, Phase::Free);
    }

    #[test]
    fn home_while_locked() {
        let mut e = phone_engine();
        let t = wib(1, 11, 40);
        let snap = e.snapshot(t).unwrap();
        for (loc, phase) in [(Loc::ID, "Terkunci"), (Loc::EN, "Locked")] {
            let v = home_view(&snap, t, false, SOON, loc);
            assert_eq!((v.phase, v.phase_label.as_str()), (Phase::Locked, phase));
            assert_eq!((v.lock_line.as_str(), v.lock_in_s), ("", None));
            assert_eq!(v.lock_in_a11y, "");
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
            let v = home_view(&snap, t, true, SOON, loc);
            assert_eq!((v.lock_line.as_str(), v.lock_in_s), (line, None));
            assert_eq!((v.phase, v.phase_label.as_str()), (Phase::Uzur, "Uzur"));
        }
    }

    #[test]
    fn home_without_lock_for_this_prayer() {
        let mut e = phone_engine();
        let t = wib(1, 11, 21);
        let mut snap = e.snapshot(t).unwrap();
        snap.countdown.as_mut().unwrap().until_lock = None; // jamak or already proven
        for (loc, label) in [(Loc::ID, "Bebas"), (Loc::EN, "Free")] {
            let v = home_view(&snap, t, false, SOON, loc);
            assert_eq!((v.phase, v.phase_label.as_str()), (Phase::NoLock, label));
            assert_eq!(v.lock_in_s, None);
        }
    }

    #[test]
    fn home_after_isya_points_to_tomorrow() {
        let mut e = phone_engine();
        let t = wib(1, 20, 0);
        let snap = e.snapshot(t).unwrap();
        // The Isya lock lasts until Subuh: Home shows this only once Isya is proven.
        for (loc, next) in [
            (Loc::ID, "Berikutnya · Subuh besok 04:06"),
            (EN12, "Next · Fajr tomorrow 4:06 AM"),
        ] {
            let v = home_view(&snap, t, false, SOON, loc);
            assert_eq!(v.next_line, next);
            assert_eq!(v.countdown_s, Some((8 * 60 + 6) * 60));
            assert!(v.rows.iter().all(|r| r.passed && !r.next));
            assert_eq!(v.now_index, 5);
        }
    }

    #[test]
    fn home_times_use_region_tz() {
        let mut e = phone_engine_with_makkah();
        let t = chrono::Utc.with_ymd_and_hms(2026, 12, 1, 6, 0, 0).unwrap();
        let v = home_view(&e.snapshot(t).unwrap(), t, false, SOON, Loc::ID);
        assert_eq!(v.rows[1].time, "12:10"); // Riyadh clock, not WIB/UTC
        assert_eq!(v.place, "SA (Asia/Riyadh) · Aladhan");
    }

    #[test]
    fn home_without_location() {
        let mut e = no_location_engine();
        let snap = e.snapshot(wib(1, 9, 0)).unwrap();
        let v = home_view(&snap, wib(1, 9, 0), false, SOON, Loc::ID);
        assert_eq!(v.state, HomeState::NoLocation);
        assert!(v.rows.is_empty() && v.place.is_empty() && v.countdown_s.is_none());
        assert_eq!(Loc::ID.t(K::WaitingLocation), "Menunggu lokasi…");
        assert_eq!(
            Loc::EN.t(K::AllowLocation),
            "Allow location so the schedule appears."
        );
    }

    #[test]
    fn home_offline_source_and_missing_schedule() {
        let mut e = no_location_engine();
        e.set_location(-6.2088, 106.8456, wib(1, 0, 0)).unwrap();
        let t = wib(1, 11, 21);
        let mut snap = e.snapshot(t).unwrap();
        let place = |snap: &Snapshot, loc| home_view(snap, t, false, SOON, loc).place;
        assert_eq!(place(&snap, Loc::ID), "KOTA JAKARTA · Hitungan offline");
        assert_eq!(place(&snap, Loc::EN), "KOTA JAKARTA · Offline calculation");
        snap.today = None;
        let v = home_view(&snap, t, false, SOON, Loc::ID);
        assert_eq!(v.state, HomeState::Loading);
        assert_eq!(v.place, "KOTA JAKARTA");
        assert!(v.rows.is_empty() && v.next_line.is_empty() && v.countdown_s.is_none());
        assert_eq!(Loc::ID.t(K::LoadingSchedule), "Memuat jadwal…");
        assert_eq!(Loc::EN.t(K::LoadingSchedule), "Loading the schedule…");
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
