//! Android-only glue: logger, JNI exports, Slint `android_main`.
mod exports;
mod shell;
mod ui;

use std::sync::atomic::AtomicBool;

/// The notification's "Buka untuk mengambil foto" was tapped (`Native.requestProof`); the UI
/// tick takes it on the lock screen.
static PROOF_REQUEST: AtomicBool = AtomicBool::new(false);

fn init_logging() {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("Pray1st")
            .with_max_level(log::LevelFilter::Info)
            // Verification greps exact lines: drop android_logger's module-path prefix.
            .format(|f, r| write!(f, "{}", r.args())),
    );
}
