//! Screen routing and the lock-screen view model (pure, host-testable).
use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;
use prayer_core::{LockPhase, Prayer, Snapshot};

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

pub fn prayer_name(p: Prayer) -> &'static str {
    match p {
        Prayer::Subuh => "Subuh",
        Prayer::Dzuhur => "Dzuhur",
        Prayer::Ashar => "Ashar",
        Prayer::Maghrib => "Maghrib",
        Prayer::Isya => "Isya",
    }
}

pub fn hhmm(t: DateTime<Utc>, tz: Tz) -> String {
    t.with_timezone(&tz).format("%H:%M").to_string()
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
pub fn lock_view(snap: &Snapshot, now: DateTime<Utc>) -> Option<LockView> {
    let LockPhase::Locked {
        key,
        prayer_start,
        proof_open,
        ..
    } = &snap.phase
    else {
        return None;
    };
    let name = prayer_name(key.prayer);
    let tz = snap.today.as_ref().map_or(Tz::UTC, |d| d.tz);
    let at = hhmm(*prayer_start, tz);
    // Ruling P8: "Menjelang" until the prayer time has come.
    let (title, subtitle) = if now < *prayer_start {
        (
            format!("Menjelang {name}"),
            format!("masuk {at} — dalam {}", hms(*prayer_start - now)),
        )
    } else {
        let ago = (now - *prayer_start).num_minutes();
        (
            format!("Waktunya {name}"),
            format!("masuk {at} ({ago} mnt lalu)"),
        )
    };
    let jamak_label = match key.prayer {
        Prayer::Dzuhur => Some("Sekalian jamak Ashar".to_string()),
        Prayer::Maghrib => Some("Sekalian jamak Isya".to_string()),
        _ => None,
    };
    Some(LockView {
        title,
        subtitle,
        proof_enabled: *proof_open,
        jamak_label,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::phone_engine;
    use prayer_core::testutil::wib;

    #[test]
    fn lock_view_before_prayer_time() {
        let mut e = phone_engine();
        let t = wib(1, 11, 40);
        let v = lock_view(&e.snapshot(t).unwrap(), t).unwrap();
        assert_eq!(v.title, "Menjelang Dzuhur"); // ruling P8
        assert_eq!(v.subtitle, "masuk 11:45 — dalam 00:05:00");
        assert!(!v.proof_enabled);
        assert_eq!(v.jamak_label.as_deref(), Some("Sekalian jamak Ashar"));
    }

    #[test]
    fn lock_view_after_prayer_time() {
        let mut e = phone_engine();
        let t = wib(1, 11, 47);
        let v = lock_view(&e.snapshot(t).unwrap(), t).unwrap();
        assert_eq!(v.title, "Waktunya Dzuhur");
        assert_eq!(v.subtitle, "masuk 11:45 (2 mnt lalu)");
        assert!(v.proof_enabled);
    }

    #[test]
    fn jamak_only_on_dzuhur_or_maghrib() {
        let mut e = phone_engine();
        let t = wib(1, 15, 15); // Ashar aktif
        assert_eq!(
            lock_view(&e.snapshot(t).unwrap(), t).unwrap().jamak_label,
            None
        );
        let t = wib(1, 18, 5); // Maghrib aktif
        assert_eq!(
            lock_view(&e.snapshot(t).unwrap(), t)
                .unwrap()
                .jamak_label
                .as_deref(),
            Some("Sekalian jamak Isya")
        );
    }

    #[test]
    fn free_has_no_lock_view_and_locked_forces_lock_screen() {
        let mut e = phone_engine();
        let free = e.snapshot(wib(1, 11, 0)).unwrap();
        assert!(lock_view(&free, wib(1, 11, 0)).is_none());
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
        assert_eq!(hhmm(wib(1, 4, 6), chrono_tz::Asia::Jakarta), "04:06");
        assert_eq!(hms(Duration::seconds(3 * 3600 + 61)), "03:01:01");
        assert_eq!(hms(Duration::seconds(-5)), "00:00:00");
    }

    #[test]
    fn lock_screen_labels() {
        let slint = include_str!("../ui/lock.slint");
        assert!(slint.contains("\"Foto bukti sholat\""));
    }
}
