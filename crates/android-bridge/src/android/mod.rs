//! Android-only glue: logger, JNI exports, Slint `android_main`.
mod exports;
mod shell;
mod ui;

use std::sync::Mutex;

use crate::onboarding::Answer;

/// The first-run pop-up's answer (`Native.promptAnswer`, main thread), taken by the UI tick.
static PROMPT_ANSWER: Mutex<Option<Answer>> = Mutex::new(None);

fn init_logging() {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("Prayer")
            .with_max_level(log::LevelFilter::Info)
            // Verification greps exact lines: drop android_logger's module-path prefix.
            .format(|f, r| write!(f, "{}", r.args())),
    );
}
