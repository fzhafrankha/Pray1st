//! `AndroidConfig`: the Android shell's tuning surface, embedded from `config/android.toml`.
use prayer_core::config::ConfigError;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct AndroidConfig {
    pub ui: UiConfig,
    pub schedule: RefreshConfig,
    pub debug: DebugConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UiConfig {
    pub tick_ms: u64,
    pub thumb_px: u32,
    pub confirm_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RefreshConfig {
    pub retry_failed_after_mins: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DebugConfig {
    pub jump_margin_secs: i64,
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
        if c.ui.confirm_secs <= 0 {
            return Err(ConfigError::Invalid("ui.confirm_secs harus > 0".into()));
        }
        if c.schedule.retry_failed_after_mins <= 0 {
            return Err(ConfigError::Invalid(
                "schedule.retry_failed_after_mins harus > 0".into(),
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
    fn rejects_zero_tick() {
        let bad = include_str!("../config/android.toml").replace("tick_ms = 1000", "tick_ms = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad = include_str!("../config/android.toml").replace("thumb_px = 160", "thumb_px = 0");
        assert!(AndroidConfig::from_toml_str(&bad).is_err());
        let bad =
            include_str!("../config/android.toml").replace("confirm_secs = 6", "confirm_secs = 0");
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
