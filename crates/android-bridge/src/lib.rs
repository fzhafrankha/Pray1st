//! Android shell bridge: one `App` (one `pray1st_core::Engine`) per process, exposed to Kotlin
//! via JNI and rendered with Slint. Logic lives in host-testable modules; `android/` is glue.
pub mod app;
pub mod clock;
pub mod config;
pub mod history;
pub mod i18n;
pub mod net;
pub mod onboarding;
pub mod proof;
pub mod settings_view;
pub mod view;

#[cfg(target_os = "android")]
mod android;
#[cfg(test)]
mod testsupport;
