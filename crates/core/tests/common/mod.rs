//! Engine constructors for integration tests (time/HTTP/JPEG helpers live in `prayer_core::testutil`).
#![allow(dead_code)]

use chrono::{DateTime, NaiveDate, Utc};
use prayer_core::testutil::{FakeHttp, wib};
use prayer_core::{Config, DeviceIdentity, DeviceKind, Engine, Prayer, PrayerKey, Store};

const MYQURAN: &str = include_str!("../fixtures/myquran_1301_2026_12.json");
const ALADHAN: &str = include_str!("../fixtures/aladhan_makkah_2026_12.json");
const MQ_URL: &str = "https://api.myquran.com/v2/sholat/jadwal/1301/2026/12";
const AL_MAKKAH_URL: &str =
    "https://api.aladhan.com/v1/calendar/2026/12?latitude=21.4225&longitude=39.8262&method=4";

fn jakarta_engine(http: FakeHttp, id: &str, kind: DeviceKind) -> Engine {
    jakarta_engine_at(http, id, kind, wib(1, 0, 0))
}

fn jakarta_engine_at(http: FakeHttp, id: &str, kind: DeviceKind, at: DateTime<Utc>) -> Engine {
    let device = DeviceIdentity {
        id: id.into(),
        kind,
    };
    let store = Store::open_in_memory().unwrap();
    let mut e = Engine::new(Config::embedded(), store, Box::new(http), device);
    e.set_location(-6.2088, 106.8456, at).unwrap();
    e
}

pub fn phone_engine_jakarta() -> Engine {
    jakarta_engine(
        FakeHttp::with(MQ_URL, MYQURAN),
        "phone",
        DeviceKind::Primary,
    )
}

/// Phone engine first located (history start) at `at`.
pub fn phone_engine_jakarta_located_at(at: DateTime<Utc>) -> Engine {
    jakarta_engine_at(
        FakeHttp::with(MQ_URL, MYQURAN),
        "phone",
        DeviceKind::Primary,
        at,
    )
}

pub fn laptop_engine_jakarta() -> Engine {
    jakarta_engine(
        FakeHttp::with(MQ_URL, MYQURAN),
        "laptop",
        DeviceKind::Linked,
    )
}

pub fn phone_engine_with_both_fixtures() -> Engine {
    let http = FakeHttp::with(MQ_URL, MYQURAN).and(AL_MAKKAH_URL, ALADHAN);
    jakarta_engine(http, "phone", DeviceKind::Primary)
}

pub fn phone_engine_offline_jakarta() -> Engine {
    jakarta_engine(FakeHttp::empty(), "phone", DeviceKind::Primary)
}

pub fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

pub fn key(day: u32, prayer: Prayer) -> PrayerKey {
    PrayerKey {
        date: d(day),
        prayer,
    }
}
