//! Slint UI on `android.app.NativeActivity`.
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use super::shell;
use crate::app::{App, NO_APP_TEXT, app};
use crate::view::{self, BackAction, back_action, home_view, lock_view, screen_for};

slint::include_modules!();

fn to_slint(s: view::Screen) -> Screen {
    match s {
        view::Screen::Home => Screen::Home,
        view::Screen::Lock => Screen::Lock,
        view::Screen::Settings => Screen::Settings,
        view::Screen::History => Screen::History,
        view::Screen::Onboarding => Screen::Onboarding,
    }
}

fn from_slint(s: Screen) -> view::Screen {
    match s {
        Screen::Home => view::Screen::Home,
        Screen::Lock => view::Screen::Lock,
        Screen::Settings => view::Screen::Settings,
        Screen::History => view::Screen::History,
        Screen::Onboarding => view::Screen::Onboarding,
    }
}

/// Keeps the last screen when the snapshot fails.
fn refresh(ui: &AppWindow, a: &App, requested: view::Screen) {
    let now = a.now();
    let snap = a.engine().snapshot(now);
    let snap = match snap {
        Ok(s) => s,
        Err(e) => return log::error!("snapshot failed: {e}"),
    };
    let h = home_view(&snap, now);
    ui.set_region(h.region.into());
    ui.set_source(h.source.into());
    let rows: Vec<PrayerRow> = h
        .times
        .into_iter()
        .map(|(name, time, next)| PrayerRow {
            name: name.into(),
            time: time.into(),
            next,
        })
        .collect();
    ui.set_times(slint::ModelRc::new(slint::VecModel::from(rows)));
    ui.set_next_line(h.next_line.into());
    ui.set_lock_line(h.lock_line.into());
    ui.set_phase_line(h.phase_line.into());
    ui.set_confirmation(a.home_confirmation(now).into());
    ui.set_screen(to_slint(screen_for(&snap.phase, requested)));
    match lock_view(&snap, now) {
        Some(v) => {
            ui.set_lock_title(v.title.into());
            ui.set_lock_subtitle(v.subtitle.into());
            ui.set_proof_enabled(v.proof_enabled);
            ui.set_jamak_label(v.jamak_label.unwrap_or_default().into());
            ui.set_message(a.proof_message(now).into());
        }
        None => {
            a.clear_proof_state();
            ui.set_jamak(false);
        }
    }
}

#[unsafe(no_mangle)]
fn android_main(android: slint::android::AndroidApp) {
    super::init_logging();
    if let Err(e) = slint::android::init(android.clone()) {
        return log::error!("slint init failed: {e}");
    }
    let ui = match AppWindow::new() {
        Ok(ui) => ui,
        Err(e) => return log::error!("window failed: {e}"),
    };
    let timer = Timer::default();
    match app() {
        None => ui.set_region(NO_APP_TEXT.into()),
        Some(a) => {
            let requested = Rc::new(Cell::new(view::Screen::Home));
            refresh(&ui, a, requested.get());
            let (weak, req) = (ui.as_weak(), requested.clone());
            let (nav_weak, nav_req) = (ui.as_weak(), requested.clone());
            timer.start(
                TimerMode::Repeated,
                Duration::from_millis(a.cfg.ui.tick_ms),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        refresh(&ui, a, req.get());
                    }
                },
            );
            ui.on_navigate(move |s| {
                nav_req.set(from_slint(s));
                if let Some(ui) = nav_weak.upgrade() {
                    refresh(&ui, a, nav_req.get());
                }
            });
            ui.on_take_photo(move |jamak| {
                let id = a.begin_capture(a.now());
                if let Err(e) = shell::start_capture(&android, jamak, id) {
                    log::error!("start capture failed: {e}");
                    a.cancel_capture(id);
                }
            });
            let weak = ui.as_weak();
            ui.on_back_pressed(move || {
                let Some(ui) = weak.upgrade() else {
                    return false;
                };
                match back_action(from_slint(ui.get_screen())) {
                    BackAction::Consume => true,
                    BackAction::GoHome => {
                        requested.set(view::Screen::Home);
                        refresh(&ui, a, view::Screen::Home);
                        true
                    }
                    BackAction::Default => false,
                }
            });
        }
    }
    if let Err(e) = ui.run() {
        log::error!("ui run failed: {e}");
    }
}
