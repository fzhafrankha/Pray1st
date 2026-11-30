//! Android-only glue: logger, JNI exports, Slint `android_main`.
mod exports;
mod shell;
mod ui;

use prayer_core::{HttpError, HttpGet};

/// shortcut: never reaches the network (schedules fall back to offline calculation);
/// replaced by Task 6's `DeferredHttp`.
struct OfflineHttp;

impl HttpGet for OfflineHttp {
    fn get(&self, url: &str) -> Result<String, HttpError> {
        Err(HttpError(format!("offline: {url}")))
    }
}

fn init_logging() {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("Prayer")
            .with_max_level(log::LevelFilter::Info)
            // Verification greps exact lines: drop android_logger's module-path prefix.
            .format(|f, r| write!(f, "{}", r.args())),
    );
}
