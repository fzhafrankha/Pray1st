//! Screen routing and the lock-screen view model (pure, host-testable).
use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;
use pray1st_core::model::Source;
use pray1st_core::{Countdown, LockPhase, Prayer, PrayerKey, Snapshot, Status};

use crate::history::{date_long, date_text, status_key};
use crate::i18n::{K, Loc};
use crate::proof_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Lock,
    Settings,
    History,
    Onboarding,
    /// App rules (opened from Settings).
    Rules,
    /// The first-run setup screens (welcome, then the permissions, Figma 01–04).
    Setup,
    /// "Proof accepted" (Figma 11), after an accepted photo.
    Proof,
    /// Uzur mode (Figma 15), opened from Settings.
    Uzur,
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
        Screen::Rules | Screen::Uzur => BackAction::GoTo(Screen::Settings),
        // The setup's own Back (previous page) runs first; on its first page Back leaves.
        Screen::Setup => BackAction::Default,
        _ => BackAction::GoTo(Screen::Home),
    }
}

/// Stable Indonesian prayer name for file names and logs (screens use `Loc::prayer`).
pub fn prayer_name(p: Prayer) -> &'static str {
    Loc::ID.prayer(p)
}

/// Clock zone of the region's schedule (UTC when there is none).
pub fn snap_tz(snap: &Snapshot) -> Tz {
    snap.today.as_ref().map_or(Tz::UTC, |d| d.tz)
}

/// Minutes between lock start and the prayer time.
fn lead_mins(c: &Countdown, until_lock: Duration) -> i64 {
    (c.until_prayer - until_lock).num_minutes()
}

/// "15:10 WIB": the clock time with the zone abbreviation of `tz` ("+03" where there is none).
pub fn clock_zone(loc: Loc, t: DateTime<Utc>, tz: Tz) -> String {
    format!("{} {}", loc.clock(t, tz), t.with_timezone(&tz).format("%Z"))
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
    /// Caption under the waiting (not yet tappable) photo button.
    pub proof_opens_at: String,
    pub jamak_label: Option<String>,
    /// "Ashar hari ini ikut tercatat Jamak…" ("" without jamak).
    pub jamak_note: String,
    /// "Jendela Dzuhur berakhir 15:10 WIB".
    pub window_end: String,
}

/// `None` while `Free`.
pub fn lock_view(snap: &Snapshot, now: DateTime<Utc>, loc: Loc) -> Option<LockView> {
    let LockPhase::Locked {
        key,
        prayer_start,
        proof_open,
        end,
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
    let jamak_with = match key.prayer {
        Prayer::Dzuhur => Some(loc.prayer(Prayer::Ashar)),
        Prayer::Maghrib => Some(loc.prayer(Prayer::Isya)),
        _ => None,
    };
    Some(LockView {
        title,
        subtitle,
        until_start_s,
        until_start_a11y: until_start_s.map_or_else(String::new, |s| countdown_a11y(loc, s)),
        proof_enabled: *proof_open,
        proof_opens_at: loc.f(K::ProofOpensAt, &[&at]),
        jamak_label: jamak_with.map(|p| loc.f(K::JamakWith, &[&p])),
        jamak_note: jamak_with.map_or_else(String::new, |p| loc.f(K::JamakNote, &[&p])),
        window_end: loc.f(
            K::WindowEnds,
            &[&name, &clock_zone(loc, *end, snap_tz(snap))],
        ),
    })
}

/// How the lock screen shows a message about the last photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// Not a failure (photo cancelled): replaces the explanation card.
    Info,
    /// The photo was refused (Figma 09).
    Error,
    /// The camera did not come back in time (Figma 10).
    Timeout,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LockNotice {
    pub kind: NoticeKind,
    pub title: String,
    pub text: String,
    pub hint: String,
}

/// The lock-screen card for proof message `k` (`App::proof_message`).
pub fn lock_notice(k: K, loc: Loc) -> LockNotice {
    let (kind, title, hint) = match k {
        K::CameraTimedOut => (
            NoticeKind::Timeout,
            loc.t(K::CameraNotBack),
            loc.t(K::CameraGraceOver),
        ),
        K::PhotoRejected => (
            NoticeKind::Error,
            loc.t(K::PhotoNotUsable),
            loc.t(K::PhotoHint),
        ),
        k if proof_text::is_error(k) => (NoticeKind::Error, loc.t(K::PhotoNotUsable), ""),
        _ => (NoticeKind::Info, "", ""),
    };
    LockNotice {
        kind,
        title: title.into(),
        text: loc.t(k).into(),
        hint: hint.into(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeState {
    NoLocation,
    Loading,
    Ready,
}

/// How the lock line on Home is stressed.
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

/// One prayer of today's schedule.
#[derive(Debug, Clone, PartialEq)]
pub struct DayRow {
    pub name: String,
    pub time: String,
    pub next: bool,
    /// "Berikutnya" on the next prayer, else today's record ("Tepat waktu", ...), else "".
    pub status: String,
    /// The record counts as prayed (on time or jamak): shown with a check.
    pub done: bool,
    /// Screen-reader label: "Maghrib 17:33, berikutnya".
    pub a11y: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HomeView {
    pub state: HomeState,
    /// "SELASA, 1 DESEMBER 2026" (region date; "" without a schedule).
    pub date_line: String,
    /// "Kota Jakarta · WIB".
    pub place: String,
    /// "Kemenag (myquran)".
    pub source: String,
    /// The schedule is the offline calculation.
    pub offline: bool,
    /// "Dzuhur" and "11:45" ("besok 04:06" for tomorrow); "" without a countdown.
    pub next_name: String,
    pub next_time: String,
    /// `next_time` split for narrow places: the clock alone and "besok"/"tomorrow" (or "").
    pub next_clock: String,
    pub next_day: String,
    pub countdown_s: Option<i64>,
    /// Changes once a minute, not every second (screen readers).
    pub countdown_a11y: String,
    /// "Kunci mulai 11:35 · 14 menit lagi", the no-lock text, or "" while locked.
    pub lock_line: String,
    pub phase: Phase,
    pub rows: Vec<DayRow>,
    /// "Terbit 05:25 · Tidak terkunci".
    pub sunrise_line: String,
}

/// "KOTA JAKARTA" -> "Kota Jakarta" (the myquran names are capitals).
pub fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or_else(String::new, |f| {
                f.to_uppercase()
                    .chain(c.flat_map(char::to_lowercase))
                    .collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `soon`: from this long before the lock start, Home marks it ([`Phase::Soon`]).
/// `records`: today's prayer records (`Store::records_between`).
pub fn home_view(
    snap: &Snapshot,
    now: DateTime<Utc>,
    uzur: bool,
    soon: Duration,
    records: &[(PrayerKey, Status)],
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
    let mut v = HomeView {
        state: HomeState::NoLocation,
        date_line: String::new(),
        place: String::new(),
        source: String::new(),
        offline: false,
        next_name: String::new(),
        next_time: String::new(),
        next_clock: String::new(),
        next_day: String::new(),
        countdown_s: None,
        countdown_a11y: String::new(),
        lock_line: String::new(),
        phase,
        rows: Vec::new(),
        sunrise_line: String::new(),
    };
    let Some(region) = &snap.region else {
        return v;
    };
    v.place = match &region.kabkota {
        Some(k) => title_case(&k.lokasi),
        None => format!("{} ({})", region.country, region.tz),
    };
    let Some(day) = &snap.today else {
        v.state = HomeState::Loading;
        return v;
    };
    v.state = HomeState::Ready;
    if region.kabkota.is_some() {
        v.place = format!("{} · {}", v.place, now.with_timezone(&day.tz).format("%Z"));
    }
    v.date_line = date_text(now.with_timezone(&day.tz).date_naive(), loc).to_uppercase();
    v.source = loc
        .t(match day.source {
            Source::MyQuran => K::SourceMyQuran,
            Source::Aladhan => K::SourceAladhan,
            Source::Offline => K::SourceOffline,
        })
        .into();
    v.offline = day.source == Source::Offline;
    v.sunrise_line = loc.f(K::SunriseLine, &[&loc.clock(day.terbit, day.tz)]);
    let next = snap
        .countdown
        .as_ref()
        .filter(|c| c.next.date == day.date)
        .map(|c| c.next.prayer);
    v.rows = Prayer::ALL
        .iter()
        .map(|&p| {
            let (name, time) = (loc.prayer(p), loc.clock(day.time(p), day.tz));
            let record = records
                .iter()
                .find(|(k, _)| k.date == day.date && k.prayer == p)
                .map(|&(_, st)| st);
            let is_next = next == Some(p);
            let status = match (is_next, record) {
                (true, _) => loc.t(K::NextRow),
                (_, Some(st)) => loc.t(status_key(st)),
                _ => "",
            };
            let a11y = match (is_next, record, day.time(p) <= now) {
                (true, _, _) => format!("{name} {time}, {}", loc.t(K::RowNext)),
                (_, Some(_), _) => format!("{name} {time}, {status}"),
                (_, None, true) => format!("{name} {time}, {}", loc.t(K::RowPassed)),
                _ => format!("{name} {time}"),
            };
            DayRow {
                name: name.into(),
                time,
                next: is_next,
                status: status.into(),
                done: !is_next && matches!(record, Some(Status::TepatWaktu | Status::Jamak)),
                a11y,
            }
        })
        .collect();
    if let Some(c) = &snap.countdown {
        let at = loc.clock(c.prayer_at, day.tz);
        v.next_name = loc.prayer(c.next.prayer).into();
        if c.next.date == day.date {
            v.next_time = at.clone();
        } else {
            v.next_time = loc.f(K::TomorrowAt, &[&at]);
            v.next_day = loc.f(K::TomorrowAt, &[&""]).trim().to_string();
        }
        v.next_clock = at;
        let s = secs(c.until_prayer);
        v.countdown_s = Some(s);
        v.countdown_a11y = countdown_a11y(loc, s);
        match (&snap.phase, c.until_lock) {
            (LockPhase::Locked { .. }, _) => {}
            (_, Some(l)) => {
                // Whole minutes, rounded up: "1 menit lagi" until the lock starts.
                let (at, mins) = (loc.clock(now + l, day.tz), (secs(l) + 59) / 60);
                v.lock_line = match (mins / 60, mins % 60) {
                    (0, m) => loc.f(K::LockStartsAt, &[&at, &m]),
                    (h, 0) => loc.f(K::LockStartsAtHours, &[&at, &h]),
                    (h, m) => loc.f(K::LockStartsAtLong, &[&at, &h, &m]),
                };
            }
            (_, None) => v.lock_line = loc.t(K::NoLock).into(),
        }
    }
    v
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotificationView {
    /// Collapsed view title; also the plain content title (screen readers, lock screen).
    pub title: String,
    /// Collapsed view text; also the plain content text.
    pub text: String,
    /// The system chronometer counts down to this instant (bridge time); `None` = no countdown.
    pub countdown_to: Option<DateTime<Utc>>,
    /// Expanded view (Figma 6:54), top left: "Dzuhur", "Waktunya Dzuhur".
    pub name: String,
    /// "Masuk 11:45 WIB" under `name`; "" = hidden.
    pub prayer_at: String,
    /// Caption under the countdown: "menuju waktu sholat" or "menuju mulai kunci".
    pub countdown_label: String,
    /// Beside the lock icon: "Kunci aktif", "Kunci mulai 11:35 (10 mnt sebelum)"; "" = hidden.
    pub lock_line: String,
    /// Elapsed share of lock start -> prayer time in permille; `None` = no progress line.
    pub progress: Option<i64>,
    /// Progress line ends: "11:35 · Mulai kunci", "11:45 · Waktu sholat".
    pub progress_start: String,
    pub progress_end: String,
    /// Expanded body text; "" = hidden.
    pub body: String,
    /// Action button: "Buka pengingat" during the lock before the prayer time, "Buka untuk
    /// mengambil foto" while the photo proof can be taken; "" = none.
    pub action: String,
    /// The action takes the photo proof (otherwise it opens the app).
    pub proof: bool,
    /// The collapsed view shows the action as a link (Figma 2:724, photo proof only); not with
    /// the guard warning, whose two lines fill the collapsed height.
    pub link: bool,
}

/// The status notification. `guard_active == false` (the AccessibilityService is not running)
/// replaces the text with a warning and hides the lock line.
pub fn notification_view(
    snap: &Snapshot,
    now: DateTime<Utc>,
    guard_active: bool,
    loc: Loc,
) -> NotificationView {
    let tz = snap_tz(snap);
    let at = |t| loc.f(K::NotifPrayerAt, &[&clock_zone(loc, t, tz)]);
    let mut v = NotificationView::default();
    match (&snap.phase, &snap.countdown) {
        // No region means no windows, so the phase is Free.
        _ if snap.region.is_none() => {
            v.title = loc.t(K::NotifWaitingTitle).into();
            v.body = loc.t(K::NotifWaitingText).into();
        }
        (
            LockPhase::Locked {
                key,
                lock_start,
                prayer_start,
                ..
            },
            _,
        ) if now < *prayer_start => {
            let name = loc.prayer(key.prayer);
            v.title = loc.f(K::NotifLockActive, &[&name, &loc.clock(*prayer_start, tz)]);
            v.name = name.into();
            v.prayer_at = at(*prayer_start);
            v.countdown_to = Some(*prayer_start);
            v.countdown_label = loc.t(K::NotifUntilPrayer).into();
            v.lock_line = loc.t(K::NotifLockOn).into();
            let span = (*prayer_start - *lock_start).num_milliseconds();
            v.progress = (span > 0)
                .then(|| ((now - *lock_start).num_milliseconds() * 1000 / span).clamp(0, 1000));
            v.progress_start = loc.f(K::NotifProgressStart, &[&loc.clock(*lock_start, tz)]);
            v.progress_end = loc.f(K::NotifProgressEnd, &[&loc.clock(*prayer_start, tz)]);
            v.body = loc.t(K::NotifProofLater).into();
            v.text = loc.t(K::NotifProofLaterShort).into();
            v.action = loc.t(K::NotifOpenReminder).into();
        }
        // The prayer time has come: the photo proof can be taken.
        (LockPhase::Locked { prayer_start, .. }, _) => {
            v.title = lock_view(snap, now, loc).map_or_else(String::new, |l| l.title);
            v.prayer_at = at(*prayer_start);
            v.lock_line = loc.t(K::NotifLockOn).into();
            v.body = loc.t(K::NotifTapProof).into();
            v.action = loc.t(K::NotifOpenProof).into();
            v.proof = true;
        }
        (LockPhase::Free, Some(c)) => {
            let name = loc.prayer(c.next.prayer);
            v.title = format!("{name} {}", loc.clock(c.prayer_at, tz));
            v.name = name.into();
            v.prayer_at = at(c.prayer_at);
            match c.until_lock {
                Some(l) => {
                    v.text = loc.f(
                        K::NotifLockStarts,
                        &[&loc.clock(now + l, tz), &lead_mins(c, l)],
                    );
                    v.lock_line = v.text.clone();
                    v.countdown_to = Some(now + l);
                    v.countdown_label = loc.t(K::NotifUntilLock).into();
                }
                None => {
                    v.body = loc.t(K::NoLock).into();
                    v.countdown_to = Some(c.prayer_at);
                    v.countdown_label = loc.t(K::NotifUntilPrayer).into();
                }
            }
        }
        (LockPhase::Free, None) => v.title = loc.t(K::AppName).into(),
    }
    if v.name.is_empty() {
        v.name = v.title.clone();
    }
    if !guard_active {
        v.body = loc.t(K::GuardInactive).into();
        v.lock_line.clear();
        v.text.clear();
    }
    if v.text.is_empty() {
        v.text = v.body.clone();
    }
    v.link = v.proof && guard_active;
    v
}

/// "Proof accepted" (Figma 11).
#[derive(Debug, Clone, PartialEq)]
pub struct ProofView {
    /// "DZUHUR · 1 DESEMBER 2026".
    pub overline: String,
    /// "Dzuhur · 11:50 WIB": the prayer and the proof time.
    pub when: String,
    /// "✓ Tepat waktu   ·   ✓ Ashar tercatat Jamak".
    pub statuses: String,
    /// "Berikutnya: Maghrib 17:58" and "Kunci mulai 17:48 WIB." (or the no-lock text); "" when
    /// there is no next prayer.
    pub next: String,
    pub next_lock: String,
}

/// `snap` is taken after the proof (the lock is over by then).
pub fn proof_view(
    key: PrayerKey,
    at: DateTime<Utc>,
    jamak: bool,
    snap: &Snapshot,
    now: DateTime<Utc>,
    loc: Loc,
) -> ProofView {
    let tz = snap_tz(snap);
    let name = loc.prayer(key.prayer);
    let mut statuses = format!("✓ {}", loc.t(K::OnTime));
    let partner = match key.prayer {
        Prayer::Dzuhur => Some(Prayer::Ashar),
        Prayer::Maghrib => Some(Prayer::Isya),
        _ => None,
    };
    if let Some(p) = partner.filter(|_| jamak) {
        let jamak = loc.f(K::ProofJamakRecorded, &[&loc.prayer(p)]);
        statuses = format!("{statuses}   ·   ✓ {jamak}");
    }
    let (next, next_lock) = match &snap.countdown {
        Some(c) => {
            let at = loc.clock(c.prayer_at, tz);
            let today = snap.today.as_ref().map(|d| d.date);
            let time = if Some(c.next.date) == today {
                at
            } else {
                loc.f(K::TomorrowAt, &[&at])
            };
            let lock = match c.until_lock {
                Some(l) => loc.f(K::ProofNextLock, &[&clock_zone(loc, now + l, tz)]),
                None => loc.t(K::NoLock).into(),
            };
            (
                loc.f(K::ProofNext, &[&loc.prayer(c.next.prayer), &time]),
                lock,
            )
        }
        None => (String::new(), String::new()),
    };
    ProofView {
        overline: format!("{name} · {}", date_long(key.date, loc)).to_uppercase(),
        when: format!("{name} · {}", clock_zone(loc, at, tz)),
        statuses,
        next,
        next_lock,
    }
}

/// What Home says about the lock guard (Q7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    /// The Accessibility service is bound and running: "Penjaga aktif".
    Active,
    /// Switched on but not bound for less than the grace period (an app update or a rebind):
    /// neither the label nor the warning.
    Starting,
    /// Switched off, or on but unbound for the whole grace period: the Figma 17 warning.
    Off,
}

/// Debounces "switched on but not running" so a rebind does not flash the warning.
#[derive(Debug, Default)]
pub struct GuardWatch {
    down_since: Option<DateTime<Utc>>,
}

impl GuardWatch {
    pub fn update(
        &mut self,
        enabled: bool,
        running: bool,
        now: DateTime<Utc>,
        grace: Duration,
    ) -> Guard {
        if running || !enabled {
            self.down_since = None;
            return if running { Guard::Active } else { Guard::Off };
        }
        // A clock set back restarts the wait rather than stretching it.
        let since = match self.down_since {
            Some(t) if t <= now => t,
            _ => now,
        };
        self.down_since = Some(since);
        if now - since >= grace {
            Guard::Off
        } else {
            Guard::Starting
        }
    }
}

/// Android's chronometer prints "14:00" under an hour and "4:58:37" under ten hours; this
/// format makes it "00:14:00" / "04:58:37" (Figma 6:54). It changes 10 h and 1 h before the
/// target, so those instants are wakes too ([`countdown_wakes`]).
pub fn countdown_format(remaining: Duration) -> &'static str {
    if remaining >= Duration::hours(10) {
        "%s"
    } else if remaining >= Duration::hours(1) {
        "0%s"
    } else {
        "00:%s"
    }
}

/// When [`countdown_format`] changes for a countdown to `to`.
pub fn countdown_wakes(to: DateTime<Utc>) -> [DateTime<Utc>; 2] {
    [to - Duration::hours(10), to - Duration::hours(1)]
}

/// Other apps' media stay paused (Android audio focus, desktop pause + repause) from the prayer
/// time of the locked prayer until it is proven or its lock window ends (user decision). The
/// rule follows the lock phase: nothing in uzur, for a prayer recorded jamak or before the
/// prayer time (the lock starts earlier).
pub fn media_hold(phase: &LockPhase, now: DateTime<Utc>) -> bool {
    matches!(phase, LockPhase::Locked { prayer_start, .. } if *prayer_start <= now)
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
    use pray1st_core::testutil::{FakeHttp, wib};
    use pray1st_core::{Config, DeviceIdentity, DeviceKind, Engine, Store};

    /// The chronometer prints "59:59", "9:59:59", "10:00:00"; padded like Figma "00:59:59".
    #[test]
    fn countdown_is_zero_padded_to_hh_mm_ss() {
        let ms = Duration::milliseconds;
        assert_eq!(countdown_format(ms(3_599_999)), "00:%s");
        assert_eq!(countdown_format(Duration::hours(1)), "0%s");
        assert_eq!(countdown_format(ms(35_999_999)), "0%s");
        assert_eq!(countdown_format(Duration::hours(10)), "%s");
        assert_eq!(countdown_format(Duration::hours(15)), "%s");
        let to = wib(1, 11, 45);
        assert_eq!(countdown_wakes(to), [wib(1, 1, 45), wib(1, 10, 45)]);
    }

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
                "Bisa dipakai mulai 11:45",
                "Sekalian jamak Ashar",
                "0 jam 5 menit lagi",
            ),
            (
                EN12,
                "Dhuhr is near",
                "starts 11:45 AM — in",
                "Available from 11:45 AM",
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
        let v = lock_view(&snap, t, Loc::ID).unwrap();
        assert_eq!(
            v.jamak_note,
            "Ashar hari ini ikut tercatat Jamak dan tidak dikunci lagi."
        );
        assert_eq!(v.window_end, "Jendela Dzuhur berakhir 15:10 WIB");
        let v = lock_view(&snap, t, EN12).unwrap();
        assert_eq!(
            v.jamak_note,
            "Today's Asr is recorded as Jamak and will not lock again."
        );
        assert_eq!(v.window_end, "The Dhuhr window ends 3:10 PM WIB");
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
            assert_eq!(v.until_start_s, None);
            assert_eq!(v.until_start_a11y, "");
            assert!(v.proof_enabled);
        }
    }

    #[test]
    fn jamak_only_on_dzuhur_or_maghrib() {
        let mut e = phone_engine();
        let t = wib(1, 15, 15); // Ashar aktif
        let v = lock_view(&e.snapshot(t).unwrap(), t, Loc::ID).unwrap();
        assert_eq!((v.jamak_label, v.jamak_note.as_str()), (None, ""));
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
        assert_eq!(
            back_action(Screen::Rules, home),
            BackAction::GoTo(Screen::Settings)
        );
    }

    #[test]
    fn lock_notices_by_message() {
        let n = lock_notice(K::PhotoRejected, Loc::ID);
        assert_eq!(n.kind, NoticeKind::Error);
        assert_eq!(n.title, "Foto belum bisa dipakai");
        assert_eq!(
            n.text,
            "Foto terlalu gelap atau polos. Coba foto lagi di tempat yang lebih terang."
        );
        assert_eq!(
            n.hint,
            "Arahkan kamera ke area yang terang dan bertekstur, misalnya sajadah."
        );
        let n = lock_notice(K::CameraTimedOut, Loc::EN);
        assert_eq!(n.kind, NoticeKind::Timeout);
        assert_eq!(n.title, "The camera has not come back");
        assert_eq!(
            n.hint,
            "The temporary camera access has ended. The lock stays on until the proof is accepted."
        );
        let n = lock_notice(K::PhotoUnreadable, Loc::EN);
        assert_eq!((n.kind, n.hint.as_str()), (NoticeKind::Error, ""));
        assert_eq!(n.title, "The photo cannot be used yet");
        let n = lock_notice(K::ProofCancelled, Loc::ID);
        assert_eq!((n.kind, n.title.as_str()), (NoticeKind::Info, ""));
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
        let subuh = PrayerKey {
            date: snap.today.as_ref().unwrap().date,
            prayer: Prayer::Subuh,
        };
        let records = [(subuh, Status::TepatWaktu)];
        for (loc, date, time, a11y, lock, row, subuh) in [
            (
                Loc::ID,
                "SELASA, 1 DESEMBER 2026",
                "11:45",
                "0 jam 24 menit lagi",
                "Kunci mulai 11:35 · 14 menit lagi",
                ("Dzuhur", "11:45", "Berikutnya", "Dzuhur 11:45, berikutnya"),
                ("Tepat waktu", "Subuh 04:06, Tepat waktu"),
            ),
            (
                EN12,
                "TUESDAY, 1 DECEMBER 2026",
                "11:45 AM",
                "0 h 24 min left",
                "Lock starts 11:35 AM · in 14 min",
                ("Dhuhr", "11:45 AM", "Next", "Dhuhr 11:45 AM, next"),
                ("On time", "Fajr 4:06 AM, On time"),
            ),
        ] {
            let v = home_view(&snap, t, false, SOON, &records, loc);
            assert_eq!(v.state, HomeState::Ready);
            assert_eq!(v.date_line, date);
            assert_eq!(v.place, "Kota Jakarta · WIB");
            assert_eq!(v.source, "Kemenag (myquran)");
            assert!(!v.offline);
            assert_eq!((v.next_name.as_str(), v.next_time.as_str()), (row.0, time));
            assert_eq!(v.countdown_s, Some(24 * 60));
            assert_eq!(v.countdown_a11y, a11y);
            assert_eq!(v.lock_line, lock);
            assert_eq!(v.phase, Phase::Free);
            let r = &v.rows[1];
            assert_eq!(
                (
                    r.name.as_str(),
                    r.time.as_str(),
                    r.status.as_str(),
                    r.a11y.as_str()
                ),
                row
            );
            assert!(r.next && !r.done);
            let r = &v.rows[0];
            assert_eq!((r.status.as_str(), r.a11y.as_str()), subuh);
            assert!(r.done && !r.next);
        }
        let v = home_view(&snap, t, false, SOON, &[], EN12);
        assert_eq!(v.rows[0].a11y, "Fajr 4:06 AM, passed");
        assert_eq!((v.rows[0].status.as_str(), v.rows[0].done), ("", false));
        assert_eq!(
            (v.rows[4].name.as_str(), v.rows[4].time.as_str()),
            ("Isha", "7:13 PM")
        );
        assert_eq!(v.rows[4].a11y, "Isha 7:13 PM");
        assert_eq!(v.sunrise_line, "Sunrise 5:25 AM · Not locked");
        let v = home_view(&snap, t, false, SOON, &[], Loc::ID);
        assert_eq!(v.sunrise_line, "Terbit 05:25 · Tidak terkunci");
    }

    #[test]
    fn home_marks_lock_soon() {
        let mut e = phone_engine();
        let t = wib(1, 11, 25);
        let snap = e.snapshot(t).unwrap();
        let v = home_view(&snap, t, false, SOON, &[], Loc::ID);
        assert_eq!(v.phase, Phase::Soon);
        assert_eq!(v.lock_line, "Kunci mulai 11:35 · 10 menit lagi");
        let v = home_view(&snap, t, false, Duration::minutes(5), &[], Loc::ID);
        assert_eq!(v.phase, Phase::Free);
        // Rounded up: 30 s before the lock it still says one minute.
        let t = wib(1, 11, 34) + Duration::seconds(30);
        let v = home_view(&e.snapshot(t).unwrap(), t, false, SOON, &[], Loc::ID);
        assert_eq!(v.lock_line, "Kunci mulai 11:35 · 1 menit lagi");
        let t = wib(1, 9, 0);
        let snap = e.snapshot(t).unwrap();
        let v = home_view(&snap, t, false, SOON, &[], Loc::ID);
        assert_eq!(v.lock_line, "Kunci mulai 11:35 · 2 jam 35 menit lagi");
        let v = home_view(&snap, t, false, SOON, &[], Loc::EN);
        assert_eq!(v.lock_line, "Lock starts 11:35 · in 2 h 35 min");
    }

    #[test]
    fn home_while_locked() {
        let mut e = phone_engine();
        let t = wib(1, 11, 40);
        let snap = e.snapshot(t).unwrap();
        let v = home_view(&snap, t, false, SOON, &[], Loc::ID);
        assert_eq!((v.phase, v.lock_line.as_str()), (Phase::Locked, ""));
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
            let v = home_view(&snap, t, true, SOON, &[], loc);
            assert_eq!((v.phase, v.lock_line.as_str()), (Phase::Uzur, line));
        }
    }

    #[test]
    fn home_without_lock_for_this_prayer() {
        let mut e = phone_engine();
        let t = wib(1, 11, 21);
        let mut snap = e.snapshot(t).unwrap();
        snap.countdown.as_mut().unwrap().until_lock = None; // jamak or already proven
        let v = home_view(&snap, t, false, SOON, &[], Loc::ID);
        assert_eq!(v.phase, Phase::NoLock);
    }

    #[test]
    fn home_after_isya_points_to_tomorrow() {
        let mut e = phone_engine();
        let t = wib(1, 20, 0);
        let snap = e.snapshot(t).unwrap();
        // The Isya lock lasts until Subuh: Home shows this only once Isya is proven.
        for (loc, name, time) in [
            (Loc::ID, "Subuh", "besok 04:06"),
            (EN12, "Fajr", "tomorrow 4:06 AM"),
        ] {
            let v = home_view(&snap, t, false, SOON, &[], loc);
            assert_eq!((v.next_name.as_str(), v.next_time.as_str()), (name, time));
            let (day, clock) = time.split_once(' ').unwrap();
            assert_eq!((v.next_day.as_str(), v.next_clock.as_str()), (day, clock));
            assert_eq!(v.countdown_s, Some((8 * 60 + 6) * 60));
            assert!(v.rows.iter().all(|r| !r.next));
        }
    }

    #[test]
    fn home_times_use_region_tz() {
        let mut e = phone_engine_with_makkah();
        let t = chrono::Utc.with_ymd_and_hms(2026, 12, 1, 6, 0, 0).unwrap();
        let v = home_view(&e.snapshot(t).unwrap(), t, false, SOON, &[], Loc::ID);
        assert_eq!(v.rows[1].time, "12:10"); // Riyadh clock, not WIB/UTC
        assert_eq!(v.place, "SA (Asia/Riyadh)");
        assert_eq!(v.source, "Aladhan");
    }

    #[test]
    fn home_without_location() {
        let mut e = no_location_engine();
        let snap = e.snapshot(wib(1, 9, 0)).unwrap();
        let v = home_view(&snap, wib(1, 9, 0), false, SOON, &[], Loc::ID);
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
        let v = home_view(&snap, t, false, SOON, &[], Loc::ID);
        assert_eq!((v.source.as_str(), v.offline), ("Hitungan offline", true));
        let v = home_view(&snap, t, false, SOON, &[], Loc::EN);
        assert_eq!(v.source, "Offline calculation");
        snap.today = None;
        let v = home_view(&snap, t, false, SOON, &[], Loc::ID);
        assert_eq!(v.state, HomeState::Loading);
        assert_eq!(v.place, "Kota Jakarta");
        assert!(v.rows.is_empty() && v.next_name.is_empty() && v.countdown_s.is_none());
        assert_eq!(Loc::ID.t(K::LoadingSchedule), "Memuat jadwal…");
        assert_eq!(Loc::EN.t(K::LoadingSchedule), "Loading the schedule…");
    }

    #[test]
    fn title_case_of_region_names() {
        assert_eq!(title_case("KOTA JAKARTA"), "Kota Jakarta");
        assert_eq!(title_case("KAB. BANDUNG BARAT"), "Kab. Bandung Barat");
    }

    /// Figma 2:104 "Sebelum kunci" (collapsed) and the 6:54 layout (expanded).
    #[test]
    fn notification_before_lock() {
        let mut e = phone_engine();
        let t = wib(1, 11, 21);
        let snap = e.snapshot(t).unwrap();
        for (loc, title, text, name, at, until) in [
            (
                Loc::ID,
                "Dzuhur 11:45",
                "Kunci mulai 11:35 (10 mnt sebelum)",
                "Dzuhur",
                "Masuk 11:45 WIB",
                "menuju mulai kunci",
            ),
            (
                EN12,
                "Dhuhr 11:45 AM",
                "Lock starts 11:35 AM (10 min before)",
                "Dhuhr",
                "Begins 11:45 AM WIB",
                "until the lock starts",
            ),
        ] {
            let n = notification_view(&snap, t, true, loc);
            assert_eq!(
                n,
                NotificationView {
                    title: title.into(),
                    text: text.into(),
                    countdown_to: Some(wib(1, 11, 35)),
                    name: name.into(),
                    prayer_at: at.into(),
                    countdown_label: until.into(),
                    lock_line: text.into(),
                    ..NotificationView::default()
                }
            );
        }
    }

    /// Figma 6:54 (lock active, 11:40) and 2:104 "Waktu masuk" (11:50).
    #[test]
    fn notification_locked_before_and_after_prayer() {
        let mut e = phone_engine();
        let before = e.snapshot(wib(1, 11, 40)).unwrap();
        let after = e.snapshot(wib(1, 11, 50)).unwrap();
        for (loc, b, a) in [
            (
                Loc::ID,
                [
                    "Kunci aktif — Dzuhur 11:45",
                    "Foto bukti bisa diambil saat waktu masuk",
                    "Dzuhur",
                    "Masuk 11:45 WIB",
                    "menuju waktu sholat",
                    "Kunci aktif",
                    "11:35 · Mulai kunci",
                    "11:45 · Waktu sholat",
                    "Buka pengingat",
                ],
                [
                    "Waktunya Dzuhur",
                    "Ketuk untuk foto bukti sholat",
                    "Masuk 11:45 WIB",
                    "Kunci aktif",
                    "Buka untuk mengambil foto",
                ],
            ),
            (
                EN12,
                [
                    "Lock active — Dhuhr 11:45 AM",
                    "The photo proof can be taken once the prayer time begins",
                    "Dhuhr",
                    "Begins 11:45 AM WIB",
                    "until prayer time",
                    "Lock active",
                    "11:35 AM · Lock starts",
                    "11:45 AM · Prayer time",
                    "Open reminder",
                ],
                [
                    "Time for Dhuhr",
                    "Tap to take the prayer photo proof",
                    "Begins 11:45 AM WIB",
                    "Lock active",
                    "Open to take the photo",
                ],
            ),
        ] {
            let n = notification_view(&before, wib(1, 11, 40), true, loc);
            assert_eq!(
                n,
                NotificationView {
                    title: b[0].into(),
                    text: b[1].into(),
                    countdown_to: Some(wib(1, 11, 45)),
                    name: b[2].into(),
                    prayer_at: b[3].into(),
                    countdown_label: b[4].into(),
                    lock_line: b[5].into(),
                    // 11:35 -> 11:45, at 11:40: half way.
                    progress: Some(500),
                    progress_start: b[6].into(),
                    progress_end: b[7].into(),
                    // The expanded body keeps its full stop (Figma 6:78).
                    body: format!("{}.", b[1]),
                    action: b[8].into(),
                    proof: false,
                    link: false,
                }
            );
            let n = notification_view(&after, wib(1, 11, 50), true, loc);
            assert_eq!(
                n,
                NotificationView {
                    title: a[0].into(),
                    text: a[1].into(),
                    name: a[0].into(),
                    prayer_at: a[2].into(),
                    lock_line: a[3].into(),
                    body: a[1].into(),
                    action: a[4].into(),
                    proof: true,
                    link: true,
                    ..NotificationView::default()
                }
            );
        }
        // The progress line starts empty at the lock start.
        let t = wib(1, 11, 35) + Duration::seconds(1);
        let n = notification_view(&e.snapshot(t).unwrap(), t, true, Loc::ID);
        assert_eq!(n.progress, Some(1));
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
        let n = notification_view(&snap, t, false, Loc::ID);
        assert_eq!(
            (n.lock_line.as_str(), n.body.as_str()),
            ("", n.text.as_str())
        );
        let t = wib(1, 11, 40);
        let n = notification_view(&e.snapshot(t).unwrap(), t, false, Loc::ID);
        assert_eq!(n.lock_line, "");
        assert_eq!(n.action, "Buka pengingat");
        // At the prayer time the warning keeps the button, not the collapsed link.
        let t = wib(1, 11, 50);
        let n = notification_view(&e.snapshot(t).unwrap(), t, false, Loc::ID);
        assert_eq!((n.proof, n.link), (true, false));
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
                "Pray1st",
            ),
            (
                Loc::EN,
                ("Dhuhr 11:45", "No lock (uzur, jamak, or already proven)"),
                (
                    "Waiting for location",
                    "Allow location so the schedule appears",
                ),
                "Pray1st",
            ),
        ] {
            let n = notification_view(&uzur, t, true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), uzur_text);
            assert_eq!(n.countdown_to, Some(wib(1, 11, 45)));
            // Expanded: no lock line, no progress, no action; the no-lock text is the body.
            assert_eq!((n.lock_line.as_str(), n.body.as_str()), ("", uzur_text.1));
            assert_eq!((n.progress, n.action.as_str()), (None, ""));
            assert_eq!(n.countdown_label, loc.t(K::NotifUntilPrayer));
            let n = notification_view(&nowhere, t, true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), wait);
            assert_eq!(n.countdown_to, None);
            let n = notification_view(&no_countdown, t, true, loc);
            assert_eq!((n.title.as_str(), n.text.as_str()), (fallback, ""));
            assert_eq!(n.name, fallback);
        }
        assert_eq!(Loc::ID.t(K::NotifUntilPrayer), "menuju waktu sholat");
        assert_eq!(Loc::EN.t(K::NotifUntilPrayer), "until prayer time");
    }

    /// Above an hour the lock line counts hours and minutes, never "293 menit".
    #[test]
    fn lock_line_minutes_and_hours() {
        let mut e = phone_engine();
        let lock = wib(1, 11, 35);
        let mut line = |mins: i64, loc| {
            let t = lock - Duration::minutes(mins);
            home_view(&e.snapshot(t).unwrap(), t, false, SOON, &[], loc).lock_line
        };
        assert_eq!(line(59, Loc::ID), "Kunci mulai 11:35 · 59 menit lagi");
        assert_eq!(line(60, Loc::ID), "Kunci mulai 11:35 · 1 jam lagi");
        assert_eq!(line(61, Loc::ID), "Kunci mulai 11:35 · 1 jam 1 menit lagi");
        assert_eq!(
            line(293, Loc::ID),
            "Kunci mulai 11:35 · 4 jam 53 menit lagi"
        );
        assert_eq!(line(59, Loc::EN), "Lock starts 11:35 · in 59 min");
        assert_eq!(line(60, Loc::EN), "Lock starts 11:35 · in 1 h");
        assert_eq!(line(61, Loc::EN), "Lock starts 11:35 · in 1 h 1 min");
        assert_eq!(line(293, Loc::EN), "Lock starts 11:35 · in 4 h 53 min");
    }

    #[test]
    fn notification_proof_action_only_while_proof_is_possible() {
        let mut e = phone_engine();
        for (t, action) in [
            (wib(1, 11, 21), ""),
            (wib(1, 11, 40), "Buka pengingat"),
            (wib(1, 11, 50), "Buka untuk mengambil foto"),
        ] {
            let n = notification_view(&e.snapshot(t).unwrap(), t, true, Loc::ID);
            assert_eq!(n.action, action, "{t}");
            assert_eq!(n.proof, t == wib(1, 11, 50), "{t}");
        }
        let t = wib(1, 11, 50);
        let n = notification_view(&e.snapshot(t).unwrap(), t, false, Loc::EN);
        assert_eq!(n.action, "Open to take the photo");
    }

    #[test]
    fn proof_view_after_dzuhur_with_and_without_jamak() {
        let mut e = phone_engine();
        let at = wib(1, 11, 50);
        e.submit_checked_photo(Ok(true), false, at).unwrap();
        let key = PrayerKey {
            date: at.date_naive(),
            prayer: Prayer::Dzuhur,
        };
        let snap = e.snapshot(at).unwrap();
        let v = proof_view(key, at, false, &snap, at, Loc::ID);
        assert_eq!(
            v,
            ProofView {
                overline: "DZUHUR · 1 DESEMBER 2026".into(),
                when: "Dzuhur · 11:50 WIB".into(),
                statuses: "✓ Tepat waktu".into(),
                next: "Berikutnya: Ashar 15:10".into(),
                next_lock: "Kunci mulai 15:00 WIB.".into(),
            }
        );
        let v = proof_view(key, at, true, &snap, at, EN12);
        assert_eq!(v.overline, "DHUHR · 1 DECEMBER 2026");
        assert_eq!(v.when, "Dhuhr · 11:50 AM WIB");
        assert_eq!(v.statuses, "✓ On time   ·   ✓ Asr recorded as Jamak");
        assert_eq!(v.next, "Next: Asr 3:10 PM");
        let mut no_lock = snap.clone();
        no_lock.countdown.as_mut().unwrap().until_lock = None;
        let v = proof_view(key, at, true, &no_lock, at, Loc::ID);
        assert_eq!(
            v.next_lock,
            "Tidak dikunci (uzur, jamak, atau sudah dibuktikan)"
        );
        assert_eq!(
            [
                K::ProofTitle,
                K::ProofUnlocked,
                K::ProofHome,
                K::ProofHistory,
            ]
            .map(|k| (Loc::ID.t(k), Loc::EN.t(k))),
            [
                ("Alhamdulillah", "Alhamdulillah"),
                (
                    "Kunci dibuka. Foto tersimpan hanya di HP ini.",
                    "Lock lifted. The photo is stored on this phone only."
                ),
                ("Kembali ke beranda", "Back to Home"),
                ("Buka riwayat sholat", "Open prayer history"),
            ]
        );
    }

    #[test]
    fn guard_warns_only_after_the_grace() {
        let grace = Duration::seconds(10);
        let mut g = GuardWatch::default();
        let t = wib(1, 9, 0);
        assert_eq!(g.update(true, true, t, grace), Guard::Active);
        // Unbound after an update: no warning for the grace period.
        assert_eq!(g.update(true, false, t, grace), Guard::Starting);
        let s9 = t + Duration::seconds(9);
        assert_eq!(g.update(true, false, s9, grace), Guard::Starting);
        assert_eq!(g.update(true, false, t + grace, grace), Guard::Off);
        // Back again: the next unbind waits again.
        assert_eq!(g.update(true, true, t + grace, grace), Guard::Active);
        assert_eq!(g.update(true, false, t + grace, grace), Guard::Starting);
        // Switched off: at once.
        assert_eq!(g.update(false, false, t + grace, grace), Guard::Off);
        // A clock set back restarts the wait.
        let mut g = GuardWatch::default();
        g.update(true, false, t, grace);
        assert_eq!(
            g.update(true, false, t - Duration::hours(1), grace),
            Guard::Starting
        );
        assert_eq!(Loc::ID.t(K::GuardOn), "Penjaga aktif");
    }

    #[test]
    fn new_screens_go_back() {
        let h = Screen::Home;
        assert_eq!(back_action(Screen::Proof, h), BackAction::GoTo(h));
        assert_eq!(
            back_action(Screen::Uzur, h),
            BackAction::GoTo(Screen::Settings)
        );
        assert_eq!(back_action(Screen::Setup, h), BackAction::Default);
        let mut e = phone_engine();
        let locked = e.snapshot(wib(1, 11, 40)).unwrap();
        for s in [Screen::Setup, Screen::Proof, Screen::Uzur] {
            assert_eq!(screen_for(&locked.phase, s), Screen::Lock);
        }
    }

    #[test]
    fn media_hold_spans_prayer_time_to_proof_or_end() {
        let mut e = phone_engine();
        let mut hold = |t| media_hold(&e.snapshot(t).unwrap().phase, t);
        assert!(!hold(wib(1, 11, 40))); // lock on, prayer time not yet
        assert!(hold(wib(1, 11, 45)));
        assert!(hold(wib(1, 14, 0))); // still unproven
        assert!(hold(wib(1, 15, 20))); // Dzuhur missed at 15:10, Ashar due from then
        assert!(!hold(wib(2, 1, 0))); // Isya ended at midnight
        let mut e = phone_engine();
        e.submit_checked_photo(Ok(true), false, wib(1, 11, 50))
            .unwrap();
        assert!(!media_hold(
            &e.snapshot(wib(1, 11, 51)).unwrap().phase,
            wib(1, 11, 51)
        ));
        let mut e = phone_engine();
        e.set_uzur(true, wib(1, 9, 0)).unwrap();
        assert!(!media_hold(
            &e.snapshot(wib(1, 12, 0)).unwrap().phase,
            wib(1, 12, 0)
        ));
        let mut e = phone_engine();
        e.submit_checked_photo(Ok(true), true, wib(1, 11, 50))
            .unwrap(); // jamak Ashar
        assert!(!media_hold(
            &e.snapshot(wib(1, 15, 30)).unwrap().phase,
            wib(1, 15, 30)
        ));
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
