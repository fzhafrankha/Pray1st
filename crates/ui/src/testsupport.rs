//! Jakarta Engines built from core's MyQuran fixture (tests of this crate and the shells).
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use pray1st_core::testutil::{FakeHttp, wib};
use pray1st_core::{Config, DeviceIdentity, DeviceKind, Engine, Store};

pub const MQ_URL: &str = "https://api.myquran.com/v2/sholat/jadwal/1301/2026/12";
pub const MYQURAN: &str = include_str!("../../core/tests/fixtures/myquran_1301_2026_12.json");

pub const AL_MAKKAH_URL: &str =
    "https://api.aladhan.com/v1/calendar/2026/12?latitude=21.42&longitude=39.83&method=4";
pub const ALADHAN_MAKKAH: &str =
    include_str!("../../core/tests/fixtures/aladhan_makkah_2026_12.json");

/// Jakarta first, then moved to Makkah (Aladhan).
pub fn phone_engine_with_makkah() -> Engine {
    let device = DeviceIdentity {
        id: "phone".into(),
        kind: DeviceKind::Primary,
    };
    let http = FakeHttp::with(MQ_URL, MYQURAN).and(AL_MAKKAH_URL, ALADHAN_MAKKAH);
    let mut e = Engine::new(
        Config::embedded(),
        Store::open_in_memory().unwrap(),
        Box::new(http),
        device,
    );
    e.set_location(-6.2088, 106.8456, wib(1, 0, 0)).unwrap();
    e.set_location(21.4225, 39.8262, wib(1, 6, 0)).unwrap();
    e
}

pub fn phone_engine() -> Engine {
    jakarta_engine("phone", DeviceKind::Primary)
}

/// Like `phone_engine`, as a linked computer (`DeviceKind::Linked`, id `"laptop"`).
pub fn linked_engine() -> Engine {
    jakarta_engine("laptop", DeviceKind::Linked)
}

fn jakarta_engine(id: &str, kind: DeviceKind) -> Engine {
    let device = DeviceIdentity {
        id: id.into(),
        kind,
    };
    let store = Store::open_in_memory().unwrap();
    let http = Box::new(FakeHttp::with(MQ_URL, MYQURAN));
    let mut e = Engine::new(Config::embedded(), store, http, device);
    e.set_location(-6.2088, 106.8456, wib(1, 0, 0)).unwrap();
    e
}

/// `<tmp>/pray1st-android-<name>-<pid>-<n>`, unique per process and call, emptied.
pub fn temp_dir(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let d = std::env::temp_dir().join(format!("pray1st-android-{name}-{pid}-{n}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_engine_can_press_done_but_phone_cannot() {
        let mut l = linked_engine();
        assert!(l.press_done(false, wib(1, 11, 50)).is_ok());
        let mut p = phone_engine();
        assert!(matches!(
            p.press_done(false, wib(1, 11, 50)),
            Err(pray1st_core::UnlockError::WrongDevice)
        ));
    }
}
