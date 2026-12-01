//! Settings screen view model (pure, host-testable).
use chrono::{DateTime, Utc};
use prayer_core::store::StoreError;
use prayer_core::{AppRule, Engine, Prayer, SettingsError};

use crate::view::prayer_name;

/// This app's package: never listed in the settings.
pub const OWN_PACKAGE: &str = "id.prayerreminder.app";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    AlwaysAllowed,
    NeverAllowed,
    Locked,
    Allowed,
}

impl AppState {
    pub fn note(self) -> &'static str {
        match self {
            AppState::AlwaysAllowed => "Selalu boleh",
            AppState::NeverAllowed => "Selalu dikunci saat waktu sholat",
            AppState::Locked => "Dikunci saat waktu sholat",
            AppState::Allowed => "Boleh dipakai",
        }
    }

    /// Fixed rows (core rules) have no usable switch.
    pub fn fixed(self) -> bool {
        matches!(self, AppState::AlwaysAllowed | AppState::NeverAllowed)
    }

    /// Switch position: on = locked during prayer time.
    pub fn locked(self) -> bool {
        matches!(self, AppState::NeverAllowed | AppState::Locked)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppRow {
    pub pkg: String,
    pub label: String,
    pub state: AppState,
    pub note: &'static str,
}

/// Installed `(package, label)` pairs sorted by label (case-insensitive); the app itself is hidden.
pub fn app_rows(
    engine: &Engine,
    installed: &[(String, String)],
    own_pkg: &str,
) -> Result<Vec<AppRow>, StoreError> {
    let allowed = engine.store().allowed_apps()?;
    let mut rows: Vec<AppRow> = installed
        .iter()
        .filter(|(pkg, _)| pkg != own_pkg)
        .map(|(pkg, label)| {
            let state = match engine.app_rule(pkg) {
                AppRule::AlwaysAllowed => AppState::AlwaysAllowed,
                AppRule::NeverAllowed => AppState::NeverAllowed,
                AppRule::UserChoice if allowed.contains(pkg) => AppState::Allowed,
                AppRule::UserChoice => AppState::Locked,
            };
            AppRow {
                pkg: pkg.clone(),
                label: label.clone(),
                state,
                note: state.note(),
            }
        })
        .collect();
    rows.sort_by_cached_key(|r| r.label.to_lowercase());
    Ok(rows)
}

/// Never below 0; the upper bound is clamped by the core.
pub fn stepped(current: u32, delta: i32, step: u32) -> u32 {
    let d = i64::from(delta) * i64::from(step);
    (i64::from(current) + d).clamp(0, i64::from(u32::MAX)) as u32
}

/// Shown when the settings screen cannot read its data (store or installed-app list).
pub const LOAD_FAILED: &str = "Gagal memuat pengaturan.";

pub fn settings_message(e: &SettingsError) -> &'static str {
    match e {
        SettingsError::Locked => "Pengaturan tidak bisa diubah selama waktu kunci.",
        SettingsError::NotAllowed => "Aplikasi ini selalu dikunci saat waktu sholat.",
        SettingsError::Store(_) => "Gagal menyimpan pengaturan. Coba lagi.",
    }
}

/// `(prayer name, "<n> mnt")` for the five lead-minute rows, in `Prayer::ALL` order.
pub fn lead_rows(engine: &Engine) -> Result<Vec<(&'static str, String)>, StoreError> {
    let s = engine.settings()?;
    Ok(Prayer::ALL
        .iter()
        .map(|p| {
            (
                prayer_name(*p),
                format!("{} mnt", s.lead_minutes[*p as usize]),
            )
        })
        .collect())
}

/// Moves the lead minutes of `Prayer::ALL[index]` by `delta` steps (out-of-range index: no-op).
pub fn change_lead(
    engine: &mut Engine,
    index: usize,
    delta: i32,
    step: u32,
    now: DateTime<Utc>,
) -> Result<(), SettingsError> {
    let Some(prayer) = Prayer::ALL.get(index).copied() else {
        return Ok(());
    };
    let current = engine.settings()?.lead_minutes[prayer as usize];
    engine.set_lead_minutes(prayer, stepped(current, delta, step), now)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::phone_engine;
    use prayer_core::SettingsError;
    use prayer_core::testutil::wib;

    #[test]
    fn app_rows_states_and_order() {
        let mut e = phone_engine();
        e.set_runtime_allowed(vec!["com.google.android.apps.nexuslauncher".into()]);
        e.set_app_allowed("com.google.android.apps.maps", true, wib(1, 9, 0))
            .unwrap();
        let installed = [
            ("com.instagram.android", "Instagram"),
            ("com.whatsapp", "WhatsApp"),
            ("com.android.settings", "Setelan"),
            ("com.google.android.apps.maps", "maps"),
            ("com.google.android.apps.nexuslauncher", "Pixel Launcher"),
            ("id.prayerreminder.app", "Pengingat Sholat"),
        ]
        .map(|(p, l)| (p.to_string(), l.to_string()));
        let rows = app_rows(&e, &installed, "id.prayerreminder.app").unwrap();
        let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Instagram", "maps", "Pixel Launcher", "Setelan", "WhatsApp"]
        );
        assert_eq!(rows[0].state, AppState::Locked);
        assert_eq!(rows[0].note, "Dikunci saat waktu sholat");
        assert_eq!(rows[1].state, AppState::Allowed);
        assert_eq!(rows[1].note, "Boleh dipakai");
        assert_eq!(rows[2].state, AppState::AlwaysAllowed);
        assert_eq!(rows[2].note, "Selalu boleh");
        assert_eq!(rows[3].state, AppState::NeverAllowed);
        assert_eq!(rows[3].note, "Selalu dikunci saat waktu sholat");
        // WhatsApp is in the core always_allowed list.
        assert_eq!(rows[4].state, AppState::AlwaysAllowed);
    }

    #[test]
    fn stepped_never_negative() {
        assert_eq!(stepped(10, 1, 5), 15);
        assert_eq!(stepped(3, -1, 5), 0);
    }

    #[test]
    fn settings_messages() {
        assert_eq!(
            settings_message(&SettingsError::Locked),
            "Pengaturan tidak bisa diubah selama waktu kunci."
        );
        assert_eq!(
            settings_message(&SettingsError::NotAllowed),
            "Aplikasi ini selalu dikunci saat waktu sholat."
        );
        let store = SettingsError::Store(prayer_core::store::StoreError::Corrupt("x".into()));
        assert_eq!(
            settings_message(&store),
            "Gagal menyimpan pengaturan. Coba lagi."
        );
        assert_eq!(LOAD_FAILED, "Gagal memuat pengaturan.");
    }

    #[test]
    fn lead_rows_and_change() {
        let mut e = phone_engine();
        let rows = lead_rows(&e).unwrap();
        assert_eq!(rows[1], ("Dzuhur", "10 mnt".to_string()));
        change_lead(&mut e, 1, 1, 5, wib(1, 9, 0)).unwrap();
        change_lead(&mut e, 1, 1, 5, wib(1, 9, 0)).unwrap();
        assert_eq!(lead_rows(&e).unwrap()[1].1, "20 mnt");
        change_lead(&mut e, 1, -1, 50, wib(1, 9, 0)).unwrap();
        assert_eq!(lead_rows(&e).unwrap()[1].1, "0 mnt");
        // inside the Dzuhur lock window the change is refused
        let err = change_lead(&mut e, 0, 1, 5, wib(1, 12, 10)).unwrap_err();
        assert!(matches!(err, SettingsError::Locked));
    }
}
