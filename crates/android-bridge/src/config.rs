//! `AndroidConfig`: the Android shell's tuning surface, embedded from `config/android.toml`.
use pray1st_core::Config;
use pray1st_core::config::ConfigError;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct AndroidConfig {
    pub ui: UiConfig,
    pub schedule: RefreshConfig,
    pub location: LocationTuning,
    pub guard: GuardConfig,
    pub notification: NotificationConfig,
    pub media: MediaConfig,
    pub debug: DebugConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaConfig {
    pub refocus_min_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NotificationConfig {
    pub progress_refresh_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GuardConfig {
    pub unbound_grace_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UiConfig {
    pub tick_ms: u64,
    pub thumb_px: u32,
    pub receipt_px: u32,
    pub lead_step_minutes: u32,
    pub history_days: u32,
    pub lock_soon_mins: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RefreshConfig {
    pub retry_failed_after_mins: i64,
    pub refresh_interval_mins: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LocationTuning {
    pub min_interval_mins: i64,
    pub gps_timeout_secs: i64,
    pub gps_one_shot_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DebugConfig {
    pub jump_margin_secs: i64,
}

/// `(minTimeMs, minDistanceM)` for `LocationManager.requestLocationUpdates`.
pub fn location_request(core: &Config, a: &AndroidConfig) -> (i64, i64) {
    (
        a.location.min_interval_mins * 60_000,
        (core.location.significant_change_km * 1000.0).round() as i64,
    )
}

impl AndroidConfig {
    pub fn embedded() -> AndroidConfig {
        Self::from_toml_str(include_str!("../config/android.toml"))
            .expect("embedded android.toml valid")
    }

    /// Every number must be > 0.
    pub fn from_toml_str(s: &str) -> Result<AndroidConfig, ConfigError> {
        let c: AndroidConfig = toml::from_str(s).map_err(|e| ConfigError::Parse(e.to_string()))?;
        if c.ui.tick_ms == 0 {
            return Err(ConfigError::Invalid("ui.tick_ms harus > 0".into()));
        }
        if c.ui.thumb_px == 0 {
            return Err(ConfigError::Invalid("ui.thumb_px harus > 0".into()));
        }
        if c.ui.receipt_px == 0 {
            return Err(ConfigError::Invalid("ui.receipt_px harus > 0".into()));
        }
        if c.guard.unbound_grace_secs <= 0 {
            return Err(ConfigError::Invalid(
                "guard.unbound_grace_secs harus > 0".into(),
            ));
        }
        if c.ui.lead_step_minutes == 0 {
            return Err(ConfigError::Invalid(
                "ui.lead_step_minutes harus > 0".into(),
            ));
        }
        if c.ui.history_days == 0 {
            return Err(ConfigError::Invalid("ui.history_days harus > 0".into()));
        }
        if c.ui.lock_soon_mins <= 0 {
            return Err(ConfigError::Invalid("ui.lock_soon_mins harus > 0".into()));
        }
        if c.schedule.retry_failed_after_mins <= 0 {
            return Err(ConfigError::Invalid(
                "schedule.retry_failed_after_mins harus > 0".into(),
            ));
        }
        if c.schedule.refresh_interval_mins <= 0 {
            return Err(ConfigError::Invalid(
                "schedule.refresh_interval_mins harus > 0".into(),
            ));
        }
        if c.location.min_interval_mins <= 0 {
            return Err(ConfigError::Invalid(
                "location.min_interval_mins harus > 0".into(),
            ));
        }
        if c.location.gps_timeout_secs <= 0 {
            return Err(ConfigError::Invalid(
                "location.gps_timeout_secs harus > 0".into(),
            ));
        }
        if c.location.gps_one_shot_secs <= 0 {
            return Err(ConfigError::Invalid(
                "location.gps_one_shot_secs harus > 0".into(),
            ));
        }
        if c.notification.progress_refresh_secs <= 0 {
            return Err(ConfigError::Invalid(
                "notification.progress_refresh_secs harus > 0".into(),
            ));
        }
        if c.media.refocus_min_secs <= 0 {
            return Err(ConfigError::Invalid(
                "media.refocus_min_secs harus > 0".into(),
            ));
        }
        if c.debug.jump_margin_secs <= 0 {
            return Err(ConfigError::Invalid(
                "debug.jump_margin_secs harus > 0".into(),
            ));
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_android_config_loads() {
        assert_eq!(AndroidConfig::embedded().ui.tick_ms, 1000);
        assert_eq!(
            AndroidConfig::embedded().schedule.retry_failed_after_mins,
            15
        );
    }

    #[test]
    fn location_request_from_config() {
        assert_eq!(
            location_request(&Config::embedded(), &AndroidConfig::embedded()),
            (15 * 60_000, 5_000)
        );
    }

    #[test]
    fn rejects_zero_location_and_refresh() {
        for (from, to) in [
            ("refresh_interval_mins = 60", "refresh_interval_mins = 0"),
            ("min_interval_mins = 15", "min_interval_mins = 0"),
            ("gps_timeout_secs = 90", "gps_timeout_secs = 0"),
            ("gps_one_shot_secs = 30", "gps_one_shot_secs = 0"),
            ("progress_refresh_secs = 60", "progress_refresh_secs = 0"),
            ("refocus_min_secs = 2", "refocus_min_secs = 0"),
        ] {
            let bad = include_str!("../config/android.toml").replace(from, to);
            assert!(AndroidConfig::from_toml_str(&bad).is_err(), "{from}");
        }
    }

    #[test]
    fn rejects_zero_tick() {
        let bad = include_str!("../config/android.toml").replace("tick_ms = 1000", "tick_ms = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad = include_str!("../config/android.toml").replace("thumb_px = 160", "thumb_px = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad =
            include_str!("../config/android.toml").replace("receipt_px = 1080", "receipt_px = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad = include_str!("../config/android.toml")
            .replace("unbound_grace_secs = 10", "unbound_grace_secs = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad = include_str!("../config/android.toml")
            .replace("lead_step_minutes = 5", "lead_step_minutes = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad =
            include_str!("../config/android.toml").replace("history_days = 30", "history_days = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad = include_str!("../config/android.toml")
            .replace("lock_soon_mins = 10", "lock_soon_mins = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad = include_str!("../config/android.toml")
            .replace("jump_margin_secs = 30", "jump_margin_secs = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad = include_str!("../config/android.toml").replace(
            "retry_failed_after_mins = 15",
            "retry_failed_after_mins = 0",
        );
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
    }
}
