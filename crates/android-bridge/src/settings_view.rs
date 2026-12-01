//! Settings screen view model (pure, host-testable).
use chrono::{DateTime, Utc};
use pray1st_core::store::StoreError;
use pray1st_core::{AppRule, Engine, Language, Prayer, SettingsError};

use crate::i18n::{K, Loc};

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
    pub fn note(self, loc: Loc) -> &'static str {
        loc.t(match self {
            AppState::AlwaysAllowed => K::AlwaysAllowed,
            AppState::NeverAllowed => K::NeverAllowed,
            AppState::Locked => K::AppLocked,
            AppState::Allowed => K::AppAllowed,
        })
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
    loc: Loc,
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
                note: state.note(loc),
            }
        })
        .collect();
    rows.sort_by_cached_key(|r| r.label.to_lowercase());
    Ok(rows)
}

/// The App rules search (Figma 14): rows whose label contains `query`, ignoring case and
/// surrounding spaces; an empty query keeps every row.
pub fn filter_rows(rows: Vec<AppRow>, query: &str) -> Vec<AppRow> {
    let q = query.trim().to_lowercase();
    rows.into_iter()
        .filter(|r| r.label.to_lowercase().contains(&q))
        .collect()
}

/// Never below 0; the upper bound is clamped by the core.
pub fn stepped(current: u32, delta: i32, step: u32) -> u32 {
    let d = i64::from(delta) * i64::from(step);
    (i64::from(current) + d).clamp(0, i64::from(u32::MAX)) as u32
}

pub fn settings_message(e: &SettingsError) -> K {
    match e {
        SettingsError::Locked => K::SettingsLocked,
        SettingsError::NotAllowed => K::SettingsNotAllowed,
        SettingsError::Store(_) => K::SettingsStoreFailed,
    }
}

/// `(prayer name, "<n> mnt")` for the five lead-minute rows, in `Prayer::ALL` order.
pub fn lead_rows(engine: &Engine, loc: Loc) -> Result<Vec<(&'static str, String)>, StoreError> {
    let s = engine.settings()?;
    Ok(Prayer::ALL
        .iter()
        .map(|p| {
            (
                loc.prayer(*p),
                loc.f(K::Minutes, &[&s.lead_minutes[*p as usize]]),
            )
        })
        .collect())
}

/// The language choices of the settings screen, in this order (index = Slint button).
pub const LANGUAGES: [(Language, K); 3] = [
    (Language::System, K::LanguageSystem),
    (Language::Indonesian, K::LanguageId),
    (Language::English, K::LanguageEn),
];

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
    use pray1st_core::SettingsError;
    use pray1st_core::testutil::wib;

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
        let rows = app_rows(&e, &installed, "id.prayerreminder.app", Loc::ID).unwrap();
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
        let labels = |q: &str| {
            filter_rows(rows.clone(), q)
                .into_iter()
                .map(|r| r.label)
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(" MAPS "), ["maps"]);
        assert_eq!(labels("la"), ["Pixel Launcher", "Setelan"]);
        assert_eq!(labels("").len(), 5);
        assert!(labels("tiktok").is_empty());
        assert_eq!(
            [K::SearchApps, K::NoAppMatch].map(|k| (Loc::ID.t(k), Loc::EN.t(k))),
            [
                ("Cari aplikasi…", "Search apps…"),
                ("Tidak ada aplikasi yang cocok.", "No matching apps."),
            ]
        );
        let en = app_rows(&e, &installed, "id.prayerreminder.app", Loc::EN).unwrap();
        let notes: Vec<_> = en.iter().map(|r| r.note).collect();
        assert_eq!(
            notes,
            [
                "Locked at prayer time",
                "Allowed",
                "Always allowed",
                "Always locked at prayer time",
                "Always allowed"
            ]
        );
    }

    #[test]
    fn stepped_never_negative() {
        assert_eq!(stepped(10, 1, 5), 15);
        assert_eq!(stepped(3, -1, 5), 0);
    }

    #[test]
    fn settings_messages() {
        let store = SettingsError::Store(pray1st_core::store::StoreError::Corrupt("x".into()));
        let msg = |loc: Loc, e: &SettingsError| loc.t(settings_message(e));
        assert_eq!(
            msg(Loc::ID, &SettingsError::Locked),
            "Pengaturan tidak bisa diubah selama waktu kunci."
        );
        assert_eq!(
            msg(Loc::EN, &SettingsError::Locked),
            "Settings cannot be changed during a lock."
        );
        assert_eq!(
            msg(Loc::ID, &SettingsError::NotAllowed),
            "Aplikasi ini selalu dikunci saat waktu sholat."
        );
        assert_eq!(
            msg(Loc::EN, &SettingsError::NotAllowed),
            "This app is always locked at prayer time."
        );
        assert_eq!(
            msg(Loc::ID, &store),
            "Gagal menyimpan pengaturan. Coba lagi."
        );
        assert_eq!(
            msg(Loc::EN, &store),
            "Could not save the settings. Try again."
        );
        assert_eq!(Loc::ID.t(K::SettingsLoadFailed), "Gagal memuat pengaturan.");
        assert_eq!(
            Loc::EN.t(K::SettingsLoadFailed),
            "Could not load the settings."
        );
    }

    #[test]
    fn language_choices() {
        let names = |loc: Loc| LANGUAGES.map(|(_, k)| loc.t(k));
        assert_eq!(
            names(Loc::ID),
            ["Ikuti sistem", "Bahasa Indonesia", "English"]
        );
        assert_eq!(
            names(Loc::EN),
            ["Follow system", "Bahasa Indonesia", "English"]
        );
        assert_eq!(LANGUAGES[0].0, Language::System);
        assert_eq!(Loc::ID.t(K::LanguageHeader), "Bahasa / Language");
    }

    #[test]
    fn lead_rows_and_change() {
        let mut e = phone_engine();
        let rows = lead_rows(&e, Loc::ID).unwrap();
        assert_eq!(rows[1], ("Dzuhur", "10 mnt".to_string()));
        assert_eq!(
            lead_rows(&e, Loc::EN).unwrap()[1],
            ("Dhuhr", "10 min".to_string())
        );
        change_lead(&mut e, 1, 1, 5, wib(1, 9, 0)).unwrap();
        change_lead(&mut e, 1, 1, 5, wib(1, 9, 0)).unwrap();
        assert_eq!(lead_rows(&e, Loc::ID).unwrap()[1].1, "20 mnt");
        change_lead(&mut e, 1, -1, 50, wib(1, 9, 0)).unwrap();
        assert_eq!(lead_rows(&e, Loc::ID).unwrap()[1].1, "0 mnt");
        // inside the Dzuhur lock window the change is refused
        let err = change_lead(&mut e, 0, 1, 5, wib(1, 12, 10)).unwrap_err();
        assert!(matches!(err, SettingsError::Locked));
    }
}
