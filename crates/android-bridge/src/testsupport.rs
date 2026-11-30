//! Jakarta Engine/App built from core's MyQuran fixture (tests only).
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use prayer_core::testutil::{FakeHttp, wib};
use prayer_core::{Config, DeviceIdentity, DeviceKind, Engine, Store};

use crate::app::App;

pub const MQ_URL: &str = "https://api.myquran.com/v2/sholat/jadwal/1301/2026/12";
pub const MYQURAN: &str = include_str!("../../core/tests/fixtures/myquran_1301_2026_12.json");

pub fn phone_engine() -> Engine {
    let device = DeviceIdentity {
        id: "phone".into(),
        kind: DeviceKind::Primary,
    };
    let store = Store::open_in_memory().unwrap();
    let http = Box::new(FakeHttp::with(MQ_URL, MYQURAN));
    let mut e = Engine::new(Config::embedded(), store, http, device);
    e.set_location(-6.2088, 106.8456, wib(1, 0, 0)).unwrap();
    e
}

pub fn jakarta_app(dir: &Path) -> App {
    let a = App::new(
        dir,
        "phone",
        Box::new(FakeHttp::with(MQ_URL, MYQURAN)),
        wib(1, 0, 0),
    )
    .unwrap();
    a.engine()
        .set_location(-6.2088, 106.8456, wib(1, 0, 0))
        .unwrap();
    a
}

/// `<tmp>/prayer-android-<name>-<pid>-<n>`, unique per process and call, emptied.
pub fn temp_dir(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let d = std::env::temp_dir().join(format!("prayer-android-{name}-{pid}-{n}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
