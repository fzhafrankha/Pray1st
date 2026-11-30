//! Slint UI on `android.app.NativeActivity`.
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use crate::app::{App, NO_APP_TEXT, app, status_line};

slint::include_modules!();

/// Keeps the last status when the snapshot fails.
fn refresh(ui: &AppWindow, a: &App) {
    match a.engine().snapshot(a.now()) {
        Ok(s) => ui.set_status(status_line(&s).into()),
        Err(e) => log::error!("snapshot failed: {e}"),
    }
}

#[unsafe(no_mangle)]
fn android_main(android: slint::android::AndroidApp) {
    super::init_logging();
    if let Err(e) = slint::android::init(android) {
        return log::error!("slint init failed: {e}");
    }
    let ui = match AppWindow::new() {
        Ok(ui) => ui,
        Err(e) => return log::error!("window failed: {e}"),
    };
    let timer = Timer::default();
    match app() {
        None => ui.set_status(NO_APP_TEXT.into()),
        Some(a) => {
            refresh(&ui, a);
            let weak = ui.as_weak();
            timer.start(
                TimerMode::Repeated,
                Duration::from_millis(a.cfg.ui.tick_ms),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        refresh(&ui, a);
                    }
                },
            );
        }
    }
    if let Err(e) = ui.run() {
        log::error!("ui run failed: {e}");
    }
}
