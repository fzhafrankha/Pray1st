//! Where this computer is: OS location > manual kab/kota > IP estimate (plan task 8).
//! Pure choices here (tested on the host); OS calls in `macos.rs` / `fallback.rs`. Logs never
//! carry more than 2 decimals of a coordinate.
use chrono::Duration;

use crate::config::LocationConfig;

#[cfg(not(target_os = "macos"))]
mod fallback;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
pub use fallback::{request, settings_url, start};
#[cfg(target_os = "macos")]
pub use macos::{request, settings_url, start};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocSource {
    Os,
    Manual,
    Ip,
}

pub type Fix = (f64, f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsLocState {
    Unknown,
    Denied,
    Authorized,
    Unavailable,
}

/// The best source that has a fix.
pub fn pick(os: Option<Fix>, manual: Option<Fix>, ip: Option<Fix>) -> Option<(Fix, LocSource)> {
    os.map(|f| (f, LocSource::Os))
        .or(manual.map(|f| (f, LocSource::Manual)))
        .or(ip.map(|f| (f, LocSource::Ip)))
}

/// A source may replace the current one unless a better one already set the location:
/// `Os` always; `Manual` unless `Os` did; `Ip` only when nothing better did.
pub fn may_replace(current: Option<LocSource>, new: LocSource) -> bool {
    match new {
        LocSource::Os => true,
        LocSource::Manual => current != Some(LocSource::Os),
        LocSource::Ip => current.is_none_or(|c| c == LocSource::Ip),
    }
}

/// `{"latitude":"-6.1750","longitude":"106.8286",…}` (strings or numbers); anything else,
/// out of range or not finite: `None`.
pub fn parse_geojs(body: &str) -> Option<Fix> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let num = |k: &str| -> Option<f64> {
        match v.get(k)? {
            serde_json::Value::String(s) => s.trim().parse().ok(),
            serde_json::Value::Number(n) => n.as_f64(),
            _ => None,
        }
    };
    let (lat, lon) = (num("latitude")?, num("longitude")?);
    let ok = lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon);
    ok.then_some((lat, lon))
}

/// Whether to ask the IP service now: only without an OS fix and without a manual choice,
/// once `os_timeout_secs` passed since start, then every `ip_refresh_mins`.
/// `last_ip` = time since the last IP request.
pub fn ip_due(
    has_os: bool,
    has_manual: bool,
    since_start: Duration,
    last_ip: Option<Duration>,
    cfg: &LocationConfig,
) -> bool {
    !has_os
        && !has_manual
        && since_start >= Duration::seconds(cfg.os_timeout_secs)
        && last_ip.is_none_or(|d| d >= Duration::minutes(cfg.ip_refresh_mins))
}

/// "-6.21,106.85": the only precision that goes into logs.
pub fn rounded(f: Fix) -> String {
    format!("{:.2},{:.2}", f.0, f.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::config::DesktopConfig;
    use pray1st_core::RegionChange;
    use pray1st_core::testutil::{FakeHttp, wib};
    use pray1st_ui::testsupport::temp_dir;

    #[test]
    fn pick_order() {
        let (os, man, ip) = (Some((-6.2, 106.8)), Some((-6.9, 107.6)), Some((1.3, 103.8)));
        assert_eq!(pick(os, man, ip), Some(((-6.2, 106.8), LocSource::Os)));
        assert_eq!(
            pick(None, man, ip),
            Some(((-6.9, 107.6), LocSource::Manual))
        );
        assert_eq!(pick(None, None, ip), Some(((1.3, 103.8), LocSource::Ip)));
        assert_eq!(pick(None, None, None), None);
    }

    #[test]
    fn ip_parse_rejects_garbage() {
        assert_eq!(
            parse_geojs(r#"{"latitude":"-6.1750","longitude":"106.8286","country_code":"ID"}"#),
            Some((-6.175, 106.8286))
        );
        assert_eq!(
            parse_geojs(r#"{"latitude":-6.5,"longitude":106.5}"#),
            Some((-6.5, 106.5))
        );
        assert_eq!(parse_geojs(r#"{"latitude":"nan","longitude":"1"}"#), None);
        assert_eq!(parse_geojs(r#"{"latitude":"95","longitude":"1"}"#), None);
        assert_eq!(parse_geojs(r#"{"latitude":"1"}"#), None);
        assert_eq!(parse_geojs("<html>"), None);
    }

    #[test]
    fn ip_only_without_os_or_manual() {
        let c = DesktopConfig::embedded().location;
        assert!(!ip_due(false, false, Duration::seconds(10), None, &c));
        assert!(ip_due(false, false, Duration::seconds(31), None, &c));
        assert!(!ip_due(true, false, Duration::seconds(31), None, &c));
        assert!(!ip_due(false, true, Duration::seconds(31), None, &c));
        assert!(!ip_due(
            false,
            false,
            Duration::hours(1),
            Some(Duration::minutes(5)),
            &c
        ));
        assert!(ip_due(
            false,
            false,
            Duration::hours(7),
            Some(Duration::hours(6)),
            &c
        ));
    }

    #[test]
    fn manual_does_not_override_os() {
        let a = App::new(
            &temp_dir("manual"),
            DesktopConfig::embedded(),
            Box::new(FakeHttp::empty()),
            wib(1, 9, 0),
        )
        .unwrap();
        a.set_location(-6.2088, 106.8456, LocSource::Os, wib(1, 9, 0))
            .unwrap();
        assert_eq!(
            a.set_location(-6.9, 107.6, LocSource::Manual, wib(1, 9, 1))
                .unwrap(),
            RegionChange::Unchanged
        );
        assert_eq!(
            a.set_location(1.3, 103.8, LocSource::Ip, wib(1, 9, 2))
                .unwrap(),
            RegionChange::Unchanged
        );
        let s = a.engine().snapshot(wib(1, 9, 3)).unwrap();
        assert_eq!(s.region.unwrap().kabkota.unwrap().id, "1301");
        assert_eq!(a.loc_source(), Some(LocSource::Os));
    }

    #[test]
    fn ip_never_overrides_manual() {
        let a = App::new(
            &temp_dir("manual-ip"),
            DesktopConfig::embedded(),
            Box::new(FakeHttp::empty()),
            wib(1, 9, 0),
        )
        .unwrap();
        a.set_location(-6.9218, 107.6070, LocSource::Manual, wib(1, 9, 0))
            .unwrap();
        assert_eq!(
            a.set_location(-6.2, 106.8, LocSource::Ip, wib(1, 9, 1))
                .unwrap(),
            RegionChange::Unchanged
        );
        assert_eq!(a.loc_source(), Some(LocSource::Manual));
        // The OS fix wins over the manual choice.
        a.set_location(-6.2088, 106.8456, LocSource::Os, wib(1, 9, 2))
            .unwrap();
        assert_eq!(a.loc_source(), Some(LocSource::Os));
    }
}
