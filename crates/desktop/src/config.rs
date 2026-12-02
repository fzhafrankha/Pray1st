//! `DesktopConfig`: the desktop shell's tuning surface, embedded from `config/desktop.toml`.
use pray1st_core::config::ConfigError;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct DesktopConfig {
    pub ui: UiConfig,
    pub schedule: RefreshConfig,
    pub notify: NotifyConfig,
    pub media: MediaConfig,
    pub location: LocationConfig,
    pub debug: DebugConfig,
    pub apps: AppsByOs,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UiConfig {
    pub tick_ms: u64,
    pub lead_step_minutes: u32,
    pub history_days: u32,
    pub lock_soon_mins: i64,
    pub sysloc_every_ticks: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RefreshConfig {
    pub retry_failed_after_mins: i64,
    pub refresh_interval_mins: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NotifyConfig {
    pub before_lock_mins: i64,
    pub late_grace_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaConfig {
    pub pause_at_prayer: bool,
    pub repause_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LocationConfig {
    pub os_timeout_secs: i64,
    pub ip_url: String,
    pub ip_refresh_mins: i64,
    pub search_limit: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DebugConfig {
    pub jump_margin_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppsByOs {
    pub macos: OsApps,
    pub windows: OsApps,
    pub linux: OsApps,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OsApps {
    pub always_allowed: Vec<String>,
    pub never_allowed: Vec<String>,
    /// Always-allowed apps the lock window offers to open, when installed (plan task 5b).
    #[serde(default)]
    pub openable: Vec<String>,
}

impl AppsByOs {
    /// The lists of the OS this build runs on (Linux and others share `linux`).
    pub fn current(&self) -> &OsApps {
        if cfg!(target_os = "macos") {
            &self.macos
        } else if cfg!(windows) {
            &self.windows
        } else {
            &self.linux
        }
    }
}

impl DesktopConfig {
    pub fn embedded() -> DesktopConfig {
        Self::from_toml_str(include_str!("../config/desktop.toml"))
            .expect("embedded desktop.toml valid")
    }

    /// Every number must be > 0 and every OS must list its always-allowed apps.
    pub fn from_toml_str(s: &str) -> Result<DesktopConfig, ConfigError> {
        let c: DesktopConfig = toml::from_str(s).map_err(|e| ConfigError::Parse(e.to_string()))?;
        let numbers = [
            ("ui.tick_ms", c.ui.tick_ms as i64),
            ("ui.lead_step_minutes", c.ui.lead_step_minutes.into()),
            ("ui.history_days", c.ui.history_days.into()),
            ("ui.lock_soon_mins", c.ui.lock_soon_mins),
            ("ui.sysloc_every_ticks", c.ui.sysloc_every_ticks.into()),
            (
                "schedule.retry_failed_after_mins",
                c.schedule.retry_failed_after_mins,
            ),
            (
                "schedule.refresh_interval_mins",
                c.schedule.refresh_interval_mins,
            ),
            ("notify.before_lock_mins", c.notify.before_lock_mins),
            ("notify.late_grace_secs", c.notify.late_grace_secs),
            ("media.repause_secs", c.media.repause_secs),
            ("location.os_timeout_secs", c.location.os_timeout_secs),
            ("location.ip_refresh_mins", c.location.ip_refresh_mins),
            ("location.search_limit", c.location.search_limit as i64),
            ("debug.jump_margin_secs", c.debug.jump_margin_secs),
        ];
        if let Some((name, _)) = numbers.iter().find(|(_, v)| *v <= 0) {
            return Err(ConfigError::Invalid(format!("{name} harus > 0")));
        }
        if !c.location.ip_url.starts_with("https://") {
            return Err(ConfigError::Invalid(
                "location.ip_url harus https://".into(),
            ));
        }
        for (os, apps) in [
            ("macos", &c.apps.macos),
            ("windows", &c.apps.windows),
            ("linux", &c.apps.linux),
        ] {
            if apps.always_allowed.is_empty() {
                return Err(ConfigError::Invalid(format!(
                    "apps.{os}.always_allowed tidak boleh kosong"
                )));
            }
            if let Some(id) = apps
                .openable
                .iter()
                .find(|id| !apps.always_allowed.contains(id))
            {
                return Err(ConfigError::Invalid(format!(
                    "apps.{os}.openable {id} harus ada di always_allowed"
                )));
            }
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_config_is_valid() {
        let c = DesktopConfig::embedded();
        assert_eq!(c.ui.tick_ms, 1000);
        assert!(
            c.apps
                .macos
                .always_allowed
                .contains(&"id.pray1st.desktop".into())
        );
        // User decision 4: System Settings is never locked.
        assert!(
            c.apps
                .macos
                .always_allowed
                .contains(&"com.apple.systempreferences".into())
        );
        assert!(c.apps.macos.never_allowed.is_empty());
        assert_eq!(
            c.apps.macos.openable,
            [
                "net.whatsapp.WhatsApp",
                "desktop.WhatsApp",
                "com.apple.FaceTime",
                "com.apple.AddressBook"
            ]
        );
    }

    #[test]
    fn config_rejects_zero_and_empty_lists() {
        let src = include_str!("../config/desktop.toml");
        let bad = src.replace("tick_ms = 1000", "tick_ms = 0");
        assert!(DesktopConfig::from_toml_str(&bad).is_err());
        let bad = src.replace("jump_margin_secs = 30", "jump_margin_secs = 0");
        assert!(DesktopConfig::from_toml_str(&bad).is_err());
        let bad = src.replace("late_grace_secs = 120", "late_grace_secs = 0");
        assert!(DesktopConfig::from_toml_str(&bad).is_err());
        let bad = src.replace(
            "openable = [\"net.whatsapp.WhatsApp\"",
            "openable = [\"com.apple.TextEdit\"",
        );
        assert!(DesktopConfig::from_toml_str(&bad).is_err());
        let bad = src.replace("repause_secs = 3", "repause_secs = 0");
        assert!(DesktopConfig::from_toml_str(&bad).is_err());
        let bad = src.replace("https://get.geojs.io", "http://get.geojs.io");
        assert!(DesktopConfig::from_toml_str(&bad).is_err());
        let (head, _) = src.split_once("[apps.linux]").unwrap();
        let bad = format!("{head}[apps.linux]\nalways_allowed = []\nnever_allowed = []\n");
        assert!(DesktopConfig::from_toml_str(&bad).is_err());
    }
}
