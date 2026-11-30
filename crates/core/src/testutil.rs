//! Shared test helpers (also exported to integration tests via feature `testutil`).
use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, TimeZone, Utc};

use crate::http::{HttpError, HttpGet};
use crate::model::{DaySchedule, Source};

/// 2026-12-`day` at local `h:m` in UTC+7, as UTC.
pub fn wib(day: u32, h: u32, m: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, day, h, m, 0).unwrap() - chrono::Duration::hours(7)
}

/// Jakarta fixture values (myquran 1301, 2026-12). `day` must be 1 or 2.
pub fn jakarta_day(day: u32) -> DaySchedule {
    let maghrib_min = match day {
        1 => 58,
        2 => 59,
        _ => panic!("jakarta_day: day must be 1 or 2"),
    };
    DaySchedule {
        date: NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
        tz: chrono_tz::Asia::Jakarta,
        subuh: wib(day, 4, 6),
        terbit: wib(day, 5, 25),
        dzuhur: wib(day, 11, 45),
        ashar: wib(day, 15, 10),
        maghrib: wib(day, 17, maghrib_min),
        isya: wib(day, 19, 12 + day),
        source: Source::MyQuran,
    }
}

/// Canned HTTP: exact URL match; unknown URL -> `Err`.
#[derive(Default)]
pub struct FakeHttp(HashMap<String, String>);

impl FakeHttp {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn with(url: &str, body: &str) -> Self {
        Self::empty().and(url, body)
    }

    pub fn and(mut self, url: &str, body: &str) -> Self {
        self.0.insert(url.into(), body.into());
        self
    }
}

impl HttpGet for FakeHttp {
    fn get(&self, url: &str) -> Result<String, HttpError> {
        self.0
            .get(url)
            .cloned()
            .ok_or_else(|| HttpError(format!("no fake response for {url}")))
    }
}

fn encode_jpeg(f: impl Fn(u32, u32) -> u8) -> Vec<u8> {
    let img = image::GrayImage::from_fn(64, 64, |x, y| image::Luma([f(x, y)]));
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut out)
        .encode_image(&img)
        .unwrap();
    out
}

/// 64x64 checkerboard (0/255, 8px squares) JPEG.
pub fn textured_jpeg() -> Vec<u8> {
    encode_jpeg(|x, y| if (x / 8 + y / 8) % 2 == 0 { 0 } else { 255 })
}

/// 64x64 all-black JPEG.
pub fn black_jpeg() -> Vec<u8> {
    encode_jpeg(|_, _| 0)
}
