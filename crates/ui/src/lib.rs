//! Shell-independent presentation shared by the Android and desktop apps: the i18n catalog,
//! view models, history, settings rows, deferred HTTP, the debug clock, and (in `slint/`) the
//! Slint tokens and components.
pub mod clock;
pub mod history;
pub mod i18n;
pub mod net;
pub mod proof_text;
pub mod settings_view;
pub mod view;

#[cfg(any(test, feature = "testsupport"))]
pub mod testsupport;
