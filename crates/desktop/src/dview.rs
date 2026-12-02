//! Desktop view models (Figma desktop frames): page header, location chip, side guard card,
//! the schedule table and the lock preparation steps. Pure functions, tested on the host.
use chrono::{DateTime, Duration, Utc};
use pray1st_core::{LockPhase, Prayer, Snapshot};
use pray1st_ui::history::{CellKind, HistoryDay};
use pray1st_ui::i18n::{K, Lang, Loc};
use pray1st_ui::settings_view::{AppRow, AppState};
use pray1st_ui::view::{
    HomeView, LockView, ProofView, clock_zone, home_view, lock_view, proof_view, snap_tz,
};

use crate::app::Receipt;
use crate::location::OsLocState;
use crate::notify::PermState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Welcome,
    Setup,
    Location,
    Home,
    History,
    Settings,
    Rules,
    Uzur,
    Proof,
}

/// What the enforcement backend can do (plan task 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardStatus {
    Active,
    /// Wayland: the lock screen covers everything instead of hiding apps.
    Limited,
    Off,
}

/// Page title and subtitle per screen (Figma desktop notes).
pub fn header(
    screen: Screen,
    phase: &LockPhase,
    now: DateTime<Utc>,
    offline: bool,
    guard: GuardStatus,
    loc: Loc,
) -> (String, String) {
    let t = |k| loc.t(k).to_string();
    match screen {
        Screen::Home => match phase {
            LockPhase::Locked {
                key, prayer_start, ..
            } if now >= *prayer_start => (
                loc.f(K::LockAfter, &[&loc.prayer(key.prayer)]),
                t(K::DSubLockAfter),
            ),
            LockPhase::Locked { .. } => (t(K::LockHeader), t(K::LockBeforeTitle)),
            LockPhase::Free if guard == GuardStatus::Off => {
                (t(K::GuardOffTitle), t(K::GuardOffSchedule))
            }
            LockPhase::Free if offline => (t(K::Greeting), t(K::OfflineTitle)),
            LockPhase::Free => (t(K::Greeting), t(K::LockBeforeTitle)),
        },
        Screen::Welcome => (t(K::DWelcomeTitle), t(K::DWelcomeSub)),
        Screen::Setup => (t(K::PermsTitle), t(K::DSetupSub)),
        Screen::Location => (t(K::ScheduleHeader), t(K::LocationHint)),
        Screen::Proof => (t(K::ProofTitle), t(K::RecordedTitle).replace('\n', " ")),
        Screen::History => (t(K::HistoryTitle), t(K::DHistorySub)),
        Screen::Settings => (t(K::Settings), t(K::DSettingsSub)),
        Screen::Rules => (t(K::AppRules), t(K::DRulesSub)),
        Screen::Uzur => (t(K::UzurMode), t(K::DUzurSub)),
    }
}

/// `("Kota Jakarta · WIB", "11:40 · Waktu setempat")`: the region and its clock; without a
/// region the device clock; `ip_source` marks a place guessed from the internet address.
pub fn location_chip(
    snap: &Snapshot,
    now: DateTime<Utc>,
    ip_source: bool,
    loc: Loc,
) -> (String, String) {
    if snap.region.is_none() {
        let local = now.with_timezone(&chrono::Local);
        let time = local
            .format(if loc.h24 { "%H:%M" } else { "%-I:%M %p" })
            .to_string();
        return (loc.t(K::DNoPlace).into(), loc.f(K::DLocalTime, &[&time]));
    }
    let place = home_view(snap, now, false, Duration::zero(), &[], loc).place;
    let line2 = if ip_source {
        loc.t(K::DIpShort).into()
    } else {
        loc.f(K::DLocalTime, &[&loc.clock(now, snap_tz(snap))])
    };
    (place, line2)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SideGuard {
    pub title: String,
    pub body: String,
    pub footnote: String,
}

/// The guard card at the bottom of the navigation; `None` when the guard is off (frame 15
/// shows the warning in the page instead).
pub fn side_guard(guard: GuardStatus, has_schedule: bool, loc: Loc) -> Option<SideGuard> {
    let (title, body) = match guard {
        GuardStatus::Active => (K::GuardOn, K::DGuardBody),
        GuardStatus::Limited => (K::DGuardLimited, K::DGuardLimitedBody),
        GuardStatus::Off => return None,
    };
    Some(SideGuard {
        title: loc.t(title).into(),
        body: loc.t(body).into(),
        footnote: if has_schedule {
            loc.t(K::DScheduleSaved).into()
        } else {
            String::new()
        },
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowBadge {
    Done,
    Active,
    Next,
    Scheduled,
    Plain,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeskRow {
    pub name: String,
    pub time: String,
    pub status: String,
    pub badge: RowBadge,
}

/// Today's table (frames `21:2`, 14). The current row is the locked prayer, else the next
/// one; rows before it have passed, rows after it are scheduled (also the next prayer while
/// another one is locked: one highlighted row only).
pub fn desk_rows(home: &HomeView, phase: &LockPhase, loc: Loc) -> Vec<DeskRow> {
    let locked = match phase {
        LockPhase::Locked { key, .. } => Prayer::ALL.iter().position(|p| *p == key.prayer),
        LockPhase::Free => None,
    };
    let current = locked.or_else(|| home.rows.iter().position(|r| r.next));
    home.rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (status, badge) = if Some(i) == locked {
                (loc.t(K::NotifLockOn).to_string(), RowBadge::Active)
            } else if r.next && locked.is_none() {
                (r.status.clone(), RowBadge::Next)
            } else if r.done {
                (format!("✓ {}", r.status), RowBadge::Done)
            } else if !r.status.is_empty() && !r.next {
                (r.status.clone(), RowBadge::Plain)
            } else if current.is_some_and(|c| i > c) {
                (loc.t(K::DScheduled).to_string(), RowBadge::Scheduled)
            } else {
                (String::new(), RowBadge::Plain)
            };
            DeskRow {
                name: r.name.clone(),
                time: r.time.clone(),
                status,
                badge,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Done,
    Current,
    Todo,
}

/// "Siapkan sholatmu" (frame `21:2`): lock on → prayer time → "I have prayed". `None` while free.
pub fn prep_steps(
    snap: &Snapshot,
    now: DateTime<Utc>,
    loc: Loc,
) -> Option<[(String, String, StepState); 3]> {
    let LockPhase::Locked {
        key,
        lock_start,
        prayer_start,
        ..
    } = &snap.phase
    else {
        return None;
    };
    let tz = snap_tz(snap);
    let lead = (*prayer_start - *lock_start).num_minutes();
    let came = now >= *prayer_start;
    use StepState::*;
    let (s1, s2, s3) = if came {
        (Done, Done, Current)
    } else {
        (Current, Todo, Todo)
    };
    Some([
        (
            loc.t(K::NotifLockOn).into(),
            loc.f(K::DStep1Body, &[&loc.clock(*lock_start, tz), &lead]),
            s1,
        ),
        (
            loc.t(K::DStep2).into(),
            format!(
                "{} · {}",
                loc.prayer(key.prayer),
                clock_zone(loc, *prayer_start, tz)
            ),
            s2,
        ),
        (loc.t(K::DStep3).into(), loc.t(K::DProofCardBody).into(), s3),
    ])
}

/// The "Pengingat sholat · sekarang" card on Home while locked (frame `21:2`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reminder {
    pub name: String,
    /// "Masuk 11:45 WIB".
    pub prayer_at: String,
    /// Seconds until the prayer time; `None` once it has come.
    pub countdown_s: Option<i64>,
    pub countdown_label: String,
    /// Beside the lock icon.
    pub line: String,
    /// Lock start → prayer time, permille.
    pub progress: i64,
    pub progress_start: String,
    pub progress_end: String,
    /// "Jendela Dzuhur berakhir 15:10 WIB".
    pub window_end: String,
}

pub fn reminder(snap: &Snapshot, now: DateTime<Utc>, loc: Loc) -> Option<Reminder> {
    let LockPhase::Locked {
        key,
        lock_start,
        prayer_start,
        end,
        ..
    } = &snap.phase
    else {
        return None;
    };
    let tz = snap_tz(snap);
    let name = loc.prayer(key.prayer);
    let span = (*prayer_start - *lock_start).num_milliseconds();
    let progress = if span > 0 {
        ((now - *lock_start).num_milliseconds() * 1000 / span).clamp(0, 1000)
    } else {
        1000
    };
    let came = now >= *prayer_start;
    Some(Reminder {
        name: name.into(),
        prayer_at: loc.f(K::NotifPrayerAt, &[&clock_zone(loc, *prayer_start, tz)]),
        countdown_s: (!came).then(|| (*prayer_start - now).num_seconds().max(0)),
        countdown_label: if came {
            loc.t(K::PrayerTimeIn).into()
        } else {
            loc.t(K::NotifUntilPrayer).into()
        },
        line: loc
            .t(if came {
                K::DSubLockAfter
            } else {
                K::LockBeforeTitle
            })
            .into(),
        progress,
        progress_start: loc.f(K::NotifProgressStart, &[&loc.clock(*lock_start, tz)]),
        progress_end: loc.f(K::NotifProgressEnd, &[&loc.clock(*prayer_start, tz)]),
        window_end: loc.f(K::WindowEnds, &[&name, &clock_zone(loc, *end, tz)]),
    })
}

/// The lock window (frames 05 and 06).
#[derive(Debug, Clone, PartialEq)]
pub struct DeskLock {
    pub view: LockView,
    /// "Masuk 11:45 WIB · dalam 5 menit" / "Masuk 11:45 WIB · 5 menit lalu".
    pub sub: String,
    pub body_title: String,
    pub body: String,
    /// Lock start → prayer time in permille; `None` once the prayer time has come.
    pub progress: Option<i64>,
    pub progress_start: String,
    pub progress_end: String,
    /// Under the "I have prayed" button.
    pub caption: String,
}

/// `None` while free. Minutes round up before the prayer time ("dalam 5 menit" until it is
/// due) and down after it.
pub fn desk_lock(snap: &Snapshot, now: DateTime<Utc>, loc: Loc) -> Option<DeskLock> {
    let view = lock_view(snap, now, loc)?;
    let LockPhase::Locked {
        lock_start,
        prayer_start,
        ..
    } = &snap.phase
    else {
        return None;
    };
    let tz = snap_tz(snap);
    let at = clock_zone(loc, *prayer_start, tz);
    let before = now < *prayer_start;
    let (sub, body_title, body, progress, caption) = if before {
        let mins = ((*prayer_start - now).num_seconds() + 59) / 60;
        let span = (*prayer_start - *lock_start).num_milliseconds();
        let progress = if span > 0 {
            ((now - *lock_start).num_milliseconds() * 1000 / span).clamp(0, 1000)
        } else {
            1000
        };
        (
            loc.f(K::DLockSubBefore, &[&at, &mins]),
            K::LockBeforeTitle,
            K::DLockBeforeBody,
            Some(progress),
            view.proof_opens_at.clone(),
        )
    } else {
        let mins = (now - *prayer_start).num_minutes();
        (
            loc.f(K::DLockSubAfter, &[&at, &mins]),
            K::DSubLockAfter,
            K::DLockAfterBody,
            None,
            loc.t(K::DPrayedCaption).into(),
        )
    };
    Some(DeskLock {
        view,
        sub,
        body_title: loc.t(body_title).into(),
        body: loc.t(body).into(),
        progress,
        progress_start: loc.f(K::NotifProgressStart, &[&loc.clock(*lock_start, tz)]),
        progress_end: loc.f(K::NotifProgressEnd, &[&loc.clock(*prayer_start, tz)]),
        caption,
    })
}

/// "Proof accepted" (frame 09, without a photo): the shared view and the list on the right.
pub fn desk_proof(
    r: &Receipt,
    snap: &Snapshot,
    now: DateTime<Utc>,
    loc: Loc,
) -> (ProofView, Vec<String>) {
    let view = proof_view(r.key, r.at, r.jamak, snap, now, loc);
    let mut lines = vec![loc.f(K::DReturnOnTime, &[&loc.prayer(r.key.prayer)])];
    let partner = match r.key.prayer {
        Prayer::Dzuhur => Some(Prayer::Ashar),
        Prayer::Maghrib => Some(Prayer::Isya),
        _ => None,
    };
    if let Some(p) = partner.filter(|_| r.jamak) {
        lines.push(loc.f(K::DReturnJamak, &[&loc.prayer(p)]));
    }
    lines.push(loc.t(K::DKeptLocal).into());
    (view, lines)
}

/// "Ringkasan hari ini" (frame 10): how many of today's prayers are in each state, in the
/// order OnTime, Jamak, Uzur, Missed, NotYet; states with none are left out.
pub fn today_summary(day: &HistoryDay, loc: Loc) -> Vec<(usize, String)> {
    [
        (CellKind::OnTime, K::OnTime),
        (CellKind::Jamak, K::Jamak),
        (CellKind::Uzur, K::Uzur),
        (CellKind::Missed, K::Missed),
        (CellKind::NotYet, K::DNotYetTime),
    ]
    .into_iter()
    .map(|(kind, k)| {
        let n = day.cells.iter().filter(|c| c.kind == kind).count();
        (n, loc.t(k).to_string())
    })
    .filter(|(n, _)| *n > 0)
    .collect()
}

/// "A", "A dan B", "A, B, dan C", "A, B, C, dan 2 lainnya" (EN without the serial comma).
pub fn join_names(names: &[&str], loc: Loc) -> String {
    let and = loc.t(K::DAnd);
    let comma = if loc.lang == Lang::Id { "," } else { "" };
    let (shown, last) = match names {
        [] => return String::new(),
        [a] => return (*a).to_string(),
        [a, b] => return format!("{a} {and} {b}"),
        [a, b, c] => (vec![*a, *b], c.to_string()),
        [a, b, c, rest @ ..] => (vec![*a, *b, *c], loc.f(K::DMore, &[&rest.len()])),
    };
    format!("{}{comma} {and} {last}", shown.join(", "))
}

/// Lock window (plan task 5b): "Tetap bisa dibuka: WhatsApp dan FaceTime" and one `(id, name,
/// "Buka <name>")` button per installed openable app; Contacts in the app's language, one
/// WhatsApp button only.
pub fn openable(apps: &[(String, String)], loc: Loc) -> (String, Vec<(String, String, String)>) {
    let mut shown: Vec<(&str, &str)> = Vec::new();
    for (id, name) in apps {
        let name = match id.as_str() {
            "com.apple.AddressBook" => loc.t(K::DChipContacts),
            _ => name.as_str(),
        };
        if !shown.iter().any(|(_, n)| *n == name) {
            shown.push((id, name));
        }
    }
    if shown.is_empty() {
        return (String::new(), Vec::new());
    }
    let names: Vec<&str> = shown.iter().map(|(_, n)| *n).collect();
    let buttons = shown
        .iter()
        .map(|(id, n)| (id.to_string(), n.to_string(), loc.f(K::DOpenApp, &[n])))
        .collect();
    (
        loc.f(K::DOpenableLine, &[&join_names(&names, loc)]),
        buttons,
    )
}

/// "Sesuai pilihanmu" (frame 12): which apps pause and which stay usable; "" when none.
pub fn policy_lines(rows: &[AppRow], loc: Loc) -> (String, String) {
    let line = |state: AppState, k: K| {
        let names: Vec<&str> = rows
            .iter()
            .filter(|r| r.state == state)
            .map(|r| r.label.as_str())
            .collect();
        if names.is_empty() {
            String::new()
        } else {
            loc.f(k, &[&join_names(&names, loc)])
        }
    };
    (
        line(AppState::Locked, K::DPolicyLocked),
        line(AppState::Allowed, K::DPolicyFree),
    )
}

/// What the Setup screen (frame 02) and the Settings permission card show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Perms {
    pub location: OsLocState,
    pub notifications: PermState,
    pub guard: GuardStatus,
    pub autostart: bool,
    /// Running from an installed app bundle (start at login is possible).
    pub installed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetupRow {
    pub key: &'static str,
    pub title: String,
    pub body: String,
    pub done: bool,
    pub button: Option<String>,
}

/// Location, notifications, guard, start at login (the camera row of the phone is gone).
pub fn setup_rows(p: &Perms, loc: Loc) -> Vec<SetupRow> {
    let t = |k: K| loc.t(k).to_string();
    let row = |key, title, body, done: bool, button: Option<K>| SetupRow {
        key,
        title: t(title),
        body: t(body),
        done,
        button: button.map(t),
    };
    let open_or = |unknown: bool, ask: K| Some(if unknown { ask } else { K::DOpenSystem });
    vec![
        row(
            "location",
            K::LocTitle,
            K::DLocShort,
            p.location == OsLocState::Authorized,
            match p.location {
                OsLocState::Authorized => None,
                s => open_or(s == OsLocState::Unknown, K::LocButton),
            },
        ),
        row(
            "notifications",
            K::NotifTitle,
            K::NotifBody,
            p.notifications == PermState::Granted,
            match p.notifications {
                PermState::Granted => None,
                s => open_or(s == PermState::Unknown, K::NotifButton),
            },
        ),
        row(
            "guard",
            K::DGuardRow,
            K::DGuardRowBody,
            p.guard != GuardStatus::Off,
            (p.guard == GuardStatus::Off).then_some(K::DGuardRestart),
        ),
        row(
            "autostart",
            K::DLoginRow,
            if p.installed {
                K::DLoginBody
            } else {
                K::DLoginDevBuild
            },
            p.autostart,
            match (p.installed, p.autostart) {
                (false, _) => None,
                (true, false) => Some(K::DLoginButton),
                (true, true) => Some(K::DLoginOff),
            },
        ),
    ]
}

/// The permissions the lock needs; start at login is optional (user decision 3).
pub fn all_done(p: &Perms) -> bool {
    p.location == OsLocState::Authorized
        && p.notifications == PermState::Granted
        && p.guard != GuardStatus::Off
}

/// `("01", "Ikuti jadwal di tempatmu")` from "01  /  Ikuti jadwal di tempatmu" (frame 01 shows
/// the number above the title).
pub fn welcome_point(k: K, loc: Loc) -> (String, String) {
    let text = loc.t(k);
    match text.split_once("  /  ") {
        Some((n, title)) => (n.into(), title.into()),
        None => (String::new(), text.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pray1st_core::testutil::wib;
    use pray1st_ui::testsupport::linked_engine;

    #[test]
    fn chip_and_header_jakarta_free() {
        let mut e = linked_engine();
        let s = e.snapshot(wib(1, 11, 21)).unwrap();
        assert_eq!(
            location_chip(&s, wib(1, 11, 21), false, Loc::ID),
            ("Kota Jakarta · WIB".into(), "11:21 · Waktu setempat".into())
        );
        assert_eq!(
            location_chip(&s, wib(1, 11, 21), true, Loc::EN).1,
            "Estimated from internet address"
        );
        assert_eq!(
            header(
                Screen::Home,
                &s.phase,
                wib(1, 11, 21),
                false,
                GuardStatus::Active,
                Loc::ID
            ),
            (
                "Assalamu’alaikum".into(),
                "Ambil jeda, siapkan sholatmu.".into()
            )
        );
        assert_eq!(
            header(
                Screen::Home,
                &s.phase,
                wib(1, 11, 21),
                true,
                GuardStatus::Active,
                Loc::EN
            )
            .1,
            "Offline, reminders keep running"
        ); // = OfflineTitle
        assert_eq!(
            header(
                Screen::Home,
                &s.phase,
                wib(1, 11, 21),
                false,
                GuardStatus::Off,
                Loc::ID
            )
            .0,
            "Penjaga kunci mati"
        );
    }

    #[test]
    fn header_while_locked_follows_prayer_time() {
        let mut e = linked_engine();
        let before = e.snapshot(wib(1, 11, 40)).unwrap();
        assert_eq!(
            header(
                Screen::Home,
                &before.phase,
                wib(1, 11, 40),
                false,
                GuardStatus::Active,
                Loc::ID
            )
            .0,
            "Fokus untuk sholat"
        );
        let after = e.snapshot(wib(1, 11, 50)).unwrap();
        assert_eq!(
            header(
                Screen::Home,
                &after.phase,
                wib(1, 11, 50),
                false,
                GuardStatus::Active,
                Loc::ID
            ),
            (
                "Waktunya Dzuhur".into(),
                "Selesaikan sholat, lalu tekan “Saya sudah sholat”.".into()
            )
        );
    }

    #[test]
    fn desk_rows_mark_active_lock_and_scheduled() {
        let mut e = linked_engine();
        let now = wib(1, 11, 40);
        let s = e.snapshot(now).unwrap();
        let h = home_view(&s, now, false, Duration::minutes(10), &[], Loc::ID);
        let rows = desk_rows(&h, &s.phase, Loc::ID);
        assert_eq!(
            (rows[1].status.as_str(), rows[1].badge),
            ("Kunci aktif", RowBadge::Active)
        );
        assert_eq!(
            (rows[2].status.as_str(), rows[2].badge),
            ("Terjadwal", RowBadge::Scheduled)
        );
        assert_eq!(
            (rows[0].status.as_str(), rows[0].badge),
            ("", RowBadge::Plain)
        );
        // After the prayer time the countdown points at Ashar; Dzuhur stays the only highlight.
        let now = wib(1, 11, 50);
        let s = e.snapshot(now).unwrap();
        let h = home_view(&s, now, false, Duration::minutes(10), &[], Loc::ID);
        let rows = desk_rows(&h, &s.phase, Loc::ID);
        assert_eq!(rows[1].badge, RowBadge::Active);
        assert_eq!(rows[2].badge, RowBadge::Scheduled);
        // Free: the next prayer is "Berikutnya", a recorded one carries a check.
        let now = wib(1, 9, 0);
        let s = e.snapshot(now).unwrap();
        let subuh = pray1st_core::PrayerKey {
            date: s.today.as_ref().unwrap().date,
            prayer: Prayer::Subuh,
        };
        let recs = [(subuh, pray1st_core::Status::TepatWaktu)];
        let h = home_view(&s, now, false, Duration::minutes(10), &recs, Loc::ID);
        let rows = desk_rows(&h, &s.phase, Loc::ID);
        assert_eq!(
            (rows[0].status.as_str(), rows[0].badge),
            ("✓ Tepat waktu", RowBadge::Done)
        );
        assert_eq!(
            (rows[1].status.as_str(), rows[1].badge),
            ("Berikutnya", RowBadge::Next)
        );
    }

    #[test]
    fn prep_steps_after_prayer_time() {
        let mut e = linked_engine();
        let s = e.snapshot(wib(1, 11, 50)).unwrap();
        let st = prep_steps(&s, wib(1, 11, 50), Loc::ID).unwrap();
        assert_eq!(st[0].2, StepState::Done);
        assert_eq!(st[1].2, StepState::Done);
        assert_eq!(
            (st[2].0.as_str(), st[2].2),
            ("Tekan “Saya sudah sholat”", StepState::Current)
        );
        assert!(prep_steps(&e.snapshot(wib(1, 9, 0)).unwrap(), wib(1, 9, 0), Loc::ID).is_none());
        let b = prep_steps(
            &e.snapshot(wib(1, 11, 40)).unwrap(),
            wib(1, 11, 40),
            Loc::ID,
        )
        .unwrap();
        assert_eq!(
            (b[0].1.as_str(), b[1].1.as_str(), b[0].2),
            (
                "Mulai 11:35 · 10 menit sebelum sholat",
                "Dzuhur · 11:45 WIB",
                StepState::Current
            )
        );
    }

    #[test]
    fn reminder_card_before_prayer_time() {
        let mut e = linked_engine();
        let r = reminder(
            &e.snapshot(wib(1, 11, 40)).unwrap(),
            wib(1, 11, 40),
            Loc::ID,
        )
        .unwrap();
        assert_eq!(
            (r.prayer_at.as_str(), r.countdown_s, r.progress),
            ("Masuk 11:45 WIB", Some(300), 500)
        );
        assert_eq!(
            (r.progress_start.as_str(), r.progress_end.as_str()),
            ("11:35 · Mulai kunci", "11:45 · Waktu sholat")
        );
        assert_eq!(r.window_end, "Jendela Dzuhur berakhir 15:10 WIB");
    }

    #[test]
    fn desk_lock_texts() {
        let mut e = linked_engine();
        let b = desk_lock(
            &e.snapshot(wib(1, 11, 40)).unwrap(),
            wib(1, 11, 40),
            Loc::ID,
        )
        .unwrap();
        assert_eq!(b.sub, "Masuk 11:45 WIB · dalam 5 menit");
        assert_eq!(b.caption, "Bisa dipakai mulai 11:45");
        assert_eq!(b.progress, Some(500));
        assert_eq!(b.body_title, "Ambil jeda, siapkan sholatmu.");
        let a = desk_lock(
            &e.snapshot(wib(1, 11, 50)).unwrap(),
            wib(1, 11, 50),
            Loc::EN,
        )
        .unwrap();
        assert_eq!(a.sub, "Started 11:45 WIB · 5 min ago");
        assert_eq!(a.caption, "Only unlocks this computer");
        assert_eq!(a.progress, None);
        assert!(desk_lock(&e.snapshot(wib(1, 9, 0)).unwrap(), wib(1, 9, 0), Loc::ID).is_none());
    }

    #[test]
    fn proof_footer_is_desktop() {
        let a = crate::testsupport::desktop_app_jakarta(&pray1st_ui::testsupport::temp_dir(
            "proof-footer",
        ));
        let r = a
            .press_done(crate::app::tests::dzuhur(), false, wib(1, 11, 50))
            .unwrap();
        let (_, lines) = desk_proof(
            &r,
            &a.engine().snapshot(wib(1, 11, 50)).unwrap(),
            wib(1, 11, 50),
            Loc::ID,
        );
        assert_eq!(
            lines,
            [
                "✓  Dzuhur tercatat tepat waktu",
                "✓  Catatan tetap di perangkatmu"
            ]
        );
        let r = Receipt { jamak: true, ..r };
        let (v, lines) = desk_proof(
            &r,
            &a.engine().snapshot(wib(1, 11, 50)).unwrap(),
            wib(1, 11, 50),
            Loc::EN,
        );
        assert_eq!(lines[1], "✓  Asr recorded as jamak");
        assert_eq!(v.when, "Dhuhr · 11:50 WIB");
    }

    #[test]
    fn side_guard_hidden_when_off() {
        assert!(side_guard(GuardStatus::Off, true, Loc::ID).is_none());
        let g = side_guard(GuardStatus::Active, true, Loc::EN).unwrap();
        assert_eq!(
            (g.title.as_str(), g.footnote.as_str()),
            ("Guard on", "Schedule saved offline")
        );
    }

    #[test]
    fn desktop_keys_have_both_languages() {
        for k in K::ALL {
            assert!(
                !Loc::ID.t(*k).is_empty() && !Loc::EN.t(*k).is_empty(),
                "{k:?}"
            );
        }
        assert_eq!(Loc::EN.t(K::DPrayed), "I have prayed");
        assert_eq!(Loc::ID.t(K::DPrayed), "Saya sudah sholat");
        assert_eq!(
            Loc::ID.t(K::DReminderOverline),
            "Pengingat sholat · sekarang"
        );
        assert_eq!(Loc::EN.t(K::DFocusTitle), "Focus stays protected");
    }
    #[test]
    fn openable_apps_line_and_buttons() {
        let apps = |v: &[(&str, &str)]| -> Vec<(String, String)> {
            v.iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect()
        };
        let all = apps(&[
            ("net.whatsapp.WhatsApp", "WhatsApp"),
            ("desktop.WhatsApp", "WhatsApp"),
            ("com.apple.FaceTime", "FaceTime"),
            ("com.apple.AddressBook", "Contacts"),
        ]);
        let (line, buttons) = openable(&all, Loc::ID);
        assert_eq!(line, "Tetap bisa dibuka: WhatsApp, FaceTime, dan Kontak");
        let ids: Vec<&str> = buttons.iter().map(|b| b.0.as_str()).collect();
        assert_eq!(
            ids,
            [
                "net.whatsapp.WhatsApp",
                "com.apple.FaceTime",
                "com.apple.AddressBook"
            ]
        );
        assert_eq!(
            (buttons[2].1.as_str(), buttons[2].2.as_str()),
            ("Kontak", "Buka Kontak")
        );
        let (line, buttons) = openable(&all[2..3], Loc::EN);
        assert_eq!(line, "Can still be opened: FaceTime");
        assert_eq!(
            buttons,
            [(
                "com.apple.FaceTime".to_string(),
                "FaceTime".to_string(),
                "Open FaceTime".to_string()
            )]
        );
        assert_eq!(openable(&[], Loc::EN), (String::new(), Vec::new()));
    }

    #[test]
    fn join_names_both_languages() {
        assert_eq!(join_names(&["Chrome"], Loc::ID), "Chrome");
        assert_eq!(
            join_names(&["Chrome", "Instagram"], Loc::ID),
            "Chrome dan Instagram"
        );
        assert_eq!(join_names(&["A", "B", "C"], Loc::ID), "A, B, dan C");
        assert_eq!(
            join_names(&["A", "B", "C", "D", "E"], Loc::ID),
            "A, B, C, dan 2 lainnya"
        );
        assert_eq!(join_names(&["A", "B"], Loc::EN), "A and B");
        assert_eq!(join_names(&["A", "B", "C"], Loc::EN), "A, B and C");
        assert_eq!(
            join_names(&["A", "B", "C", "D"], Loc::EN),
            "A, B, C and 1 more"
        );
    }

    #[test]
    fn policy_lines_follow_rows() {
        let mut e = linked_engine();
        e.set_app_allowed("com.google.Maps", true, wib(1, 9, 0))
            .unwrap();
        let inst = [
            ("com.google.Chrome", "Chrome"),
            ("com.burbn.instagram", "Instagram"),
            ("com.google.Maps", "Maps"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()));
        let rows =
            pray1st_ui::settings_view::app_rows(&e, &inst, "id.pray1st.desktop", Loc::ID).unwrap();
        assert_eq!(
            policy_lines(&rows, Loc::ID),
            (
                "Chrome dan Instagram dijeda saat kunci aktif.".into(),
                "Maps tetap bisa digunakan.".into()
            )
        );
        assert_eq!(
            policy_lines(&rows[..1], Loc::EN),
            ("Chrome pause while the lock is on.".into(), String::new())
        );
    }

    #[test]
    fn summary_counts_today() {
        let a =
            crate::testsupport::desktop_app_jakarta(&pray1st_ui::testsupport::temp_dir("summary"));
        a.press_done(crate::app::tests::dzuhur(), false, wib(1, 11, 50))
            .unwrap();
        let days = pray1st_ui::history::load_history(
            &mut a.engine(),
            wib(1, 12, 0),
            30,
            &a.data.join("journal"),
            Loc::ID,
        )
        .unwrap();
        let s = today_summary(&days[0], Loc::ID);
        assert!(s.contains(&(1, "Tepat waktu".into())));
        assert!(s.contains(&(3, "Belum masuk waktu".into()))); // Ashar, Maghrib, Isya
        assert_eq!(
            today_summary(&days[0], Loc::EN).last().unwrap().1,
            "Not yet time"
        );
    }
    #[test]
    fn setup_rows_buttons() {
        let p = Perms {
            location: OsLocState::Denied,
            notifications: PermState::Unknown,
            guard: GuardStatus::Active,
            autostart: false,
            installed: false,
        };
        let r = setup_rows(&p, Loc::ID);
        assert_eq!(
            r.iter().map(|r| r.key).collect::<Vec<_>>(),
            ["location", "notifications", "guard", "autostart"]
        );
        assert_eq!(r[0].button.as_deref(), Some("Buka pengaturan sistem"));
        assert_eq!(r[1].button.as_deref(), Some("Izinkan notifikasi"));
        assert!(r[2].done && r[2].button.is_none());
        assert_eq!(
            (r[3].body.as_str(), r[3].button.is_none()),
            (
                "Jalan saat login hanya untuk aplikasi yang terpasang.",
                true
            )
        );
        assert!(!all_done(&p));
        let on = Perms {
            location: OsLocState::Authorized,
            notifications: PermState::Granted,
            guard: GuardStatus::Off,
            autostart: true,
            installed: true,
        };
        let r = setup_rows(&on, Loc::EN);
        assert_eq!(r[0].button, None);
        assert_eq!(r[2].button.as_deref(), Some("Restart the guard"));
        assert_eq!(r[3].button.as_deref(), Some("Turn off start at login"));
        assert_eq!(Loc::ID.t(K::DLoginOff), "Matikan jalan saat login");
        assert!(!all_done(&on));
        assert!(all_done(&Perms {
            guard: GuardStatus::Limited,
            autostart: false,
            ..on
        }));
    }

    #[test]
    fn welcome_points_split_number_and_title() {
        assert_eq!(
            welcome_point(K::WelcomePoint1, Loc::ID),
            ("01".into(), "Ikuti jadwal di tempatmu".into())
        );
        assert_eq!(
            welcome_point(K::WelcomePoint3, Loc::EN),
            ("03".into(), "Come back calmly".into())
        );
    }
}
