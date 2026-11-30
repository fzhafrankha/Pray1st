use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("config parse error: {0}")]
    Parse(String),
    #[error("invalid config: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub lock: LockConfig,
    pub schedule: ScheduleConfig,
    pub methods: BTreeMap<String, MethodSpec>,
    pub photo: PhotoConfig,
    pub apps: AppsConfig,
    pub location: LocationConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LockConfig {
    pub default_lead_minutes: u32,
    pub max_lead_minutes: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScheduleConfig {
    pub myquran_base: String,
    pub aladhan_base: String,
    pub http_timeout_secs: u64,
    pub months_ahead: u32,
    pub default_method: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum OfflineMethod {
    Singapore,
    UmmAlQura,
    MuslimWorldLeague,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MethodSpec {
    pub aladhan_id: u32,
    pub offline: OfflineMethod,
    pub ihtiyat_minutes: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PhotoConfig {
    pub min_mean_luma: u8,
    pub min_luma_stddev: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppsConfig {
    pub always_allowed: Vec<String>,
    /// Lock whenever the phase is Locked; the user cannot allow them (R12).
    pub never_allowed: Vec<String>,
    pub camera_apps: Vec<String>,
    pub photo_capture_grace_secs: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LocationConfig {
    pub significant_change_km: f64,
}

impl Config {
    /// Config bawaan yang ditanam di binary; dijamin valid oleh test.
    pub fn embedded() -> Config {
        Self::from_toml_str(include_str!("../config/default.toml")).expect("embedded config valid")
    }

    pub fn from_toml_str(s: &str) -> Result<Config, ConfigError> {
        let c: Config = toml::from_str(s).map_err(|e| ConfigError::Parse(e.to_string()))?;
        c.validate()?;
        Ok(c)
    }

    /// Metode untuk kode negara; jatuh ke `default_method` jika tidak terdaftar.
    pub fn method_for(&self, country: &str) -> &MethodSpec {
        self.methods
            .get(country)
            .unwrap_or_else(|| &self.methods[&self.schedule.default_method])
    }

    fn validate(&self) -> Result<(), ConfigError> {
        let bad = |m: &str| Err(ConfigError::Invalid(m.to_string()));
        if self.lock.default_lead_minutes > self.lock.max_lead_minutes {
            return bad("lock.default_lead_minutes > max_lead_minutes");
        }
        if !self.methods.contains_key(&self.schedule.default_method) {
            return bad("schedule.default_method tidak ada di methods");
        }
        if self.schedule.myquran_base.is_empty() || self.schedule.aladhan_base.is_empty() {
            return bad("schedule base URL kosong");
        }
        if self.schedule.http_timeout_secs == 0 {
            return bad("schedule.http_timeout_secs harus > 0");
        }
        if self.apps.always_allowed.is_empty() {
            return bad("apps.always_allowed kosong (aplikasi darurat wajib ada)");
        }
        if self
            .apps
            .never_allowed
            .iter()
            .any(|a| self.apps.always_allowed.contains(a))
        {
            return bad("apps.never_allowed dan apps.always_allowed tumpang tindih");
        }
        if self.apps.photo_capture_grace_secs <= 0 {
            return bad("apps.photo_capture_grace_secs harus > 0");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_config_loads() {
        let c = Config::embedded();
        assert_eq!(c.lock.default_lead_minutes, 10);
        assert_eq!(c.method_for("ID").aladhan_id, 20);
        assert_eq!(c.method_for("SA").offline, OfflineMethod::UmmAlQura);
        assert_eq!(c.method_for("FR").aladhan_id, 3); // jatuh ke default_method
    }
    #[test]
    fn rejects_lead_above_max() {
        let bad = include_str!("../config/default.toml")
            .replace("default_lead_minutes = 10", "default_lead_minutes = 500");
        assert!(matches!(
            Config::from_toml_str(&bad),
            Err(ConfigError::Invalid(_))
        ));
    }
    #[test]
    fn rejects_overlapping_app_lists() {
        let bad = include_str!("../config/default.toml")
            .replace("never_allowed = [", "never_allowed = [\"com.whatsapp\", ");
        assert!(matches!(
            Config::from_toml_str(&bad),
            Err(ConfigError::Invalid(_))
        ));
    }
    #[test]
    fn rejects_unknown_default_method() {
        let bad = include_str!("../config/default.toml")
            .replace("default_method = \"MWL\"", "default_method = \"NOPE\"");
        assert!(matches!(
            Config::from_toml_str(&bad),
            Err(ConfigError::Invalid(_))
        ));
    }
    #[test]
    fn rejects_empty_always_allowed() {
        let src = include_str!("../config/default.toml");
        let line = src
            .lines()
            .find(|l| l.starts_with("always_allowed"))
            .unwrap();
        let bad = src.replace(line, "always_allowed = []");
        assert!(matches!(
            Config::from_toml_str(&bad),
            Err(ConfigError::Invalid(_))
        ));
    }
}
