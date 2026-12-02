//! Android shell bridge: one `App` (one `pray1st_core::Engine`) per process, exposed to Kotlin
//! via JNI and rendered with Slint. Logic lives in host-testable modules; `android/` is glue.
pub mod app;
pub mod config;
pub mod onboarding;
pub mod proof;
// Shared with the desktop app; re-exported so `crate::view::…` paths keep working.
pub use pray1st_ui::{clock, history, i18n, net, settings_view, view};

#[cfg(target_os = "android")]
mod android;
#[cfg(test)]
mod testsupport;
