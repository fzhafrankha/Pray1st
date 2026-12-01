//! Slint UI on `android.app.NativeActivity`.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use slint::android::android_activity::{MainEvent, PollEvent};
use slint::{ComponentHandle, Model, Timer, TimerMode};

use super::shell;
use crate::app::{App, NO_APP_TEXT, app};
use crate::history;
use crate::onboarding;
use crate::settings_view::{self, OWN_PACKAGE};
use crate::view::{self, BackAction, back_action, home_view, lock_view, screen_for};

use prayer_core::{LockPhase, SettingsError};

slint::include_modules!();

fn strings(v: impl Iterator<Item = String>) -> slint::ModelRc<slint::SharedString> {
    let v: Vec<slint::SharedString> = v.map(Into::into).collect();
    slint::ModelRc::new(slint::VecModel::from(v))
}

/// Loads the settings screen from the engine. Not part of `refresh`: replacing the app list
/// every tick would reset its scroll position.
fn sync_settings(ui: &AppWindow, a: &App, installed: &[(String, String)]) {
    let e = a.engine();
    let lead = settings_view::lead_rows(&e);
    let uzur = e.settings().map(|s| s.uzur);
    let apps = settings_view::app_rows(&e, installed, OWN_PACKAGE);
    if let (Ok(lead), Ok(uzur), Ok(apps)) = (lead, uzur, apps) {
        ui.set_lead_names(strings(lead.iter().map(|r| r.0.to_string())));
        ui.set_lead_values(strings(lead.into_iter().map(|r| r.1)));
        ui.set_uzur(uzur);
        let rows: Vec<AppRowUi> = apps
            .into_iter()
            .map(|r| AppRowUi {
                pkg: r.pkg.into(),
                label: r.label.into(),
                note: r.note.into(),
                toggle: r.state.locked(),
                fixed: r.state.fixed(),
            })
            .collect();
        ui.set_apps(slint::ModelRc::new(slint::VecModel::from(rows)));
    } else {
        log::error!("settings sync failed");
        ui.set_settings_message(settings_view::LOAD_FAILED.into());
    }
}

/// After a settings change: one status tick on success, show the message on failure,
/// and re-sync the screen either way (so a refused switch snaps back).
fn finish_change(
    ui: &AppWindow,
    a: &App,
    android: &slint::android::AndroidApp,
    installed: &[(String, String)],
    r: Result<(), SettingsError>,
) {
    match r {
        Ok(()) => {
            ui.set_settings_message("".into());
            shell::tick(android);
        }
        Err(e) => ui.set_settings_message(settings_view::settings_message(&e).into()),
    }
    sync_settings(ui, a, installed);
}

/// Builds the history model on entering the screen (thumbnails are decoded from disk).
fn sync_history(ui: &AppWindow, a: &App) {
    let dir = a.files.join("journal");
    // Bound first: a guard in the match scrutinee would hold the Engine mutex while thumbnails decode.
    let r = history::load_history(&mut a.engine(), a.now(), a.cfg.ui.history_days, &dir);
    match r {
        Ok(days) => {
            ui.set_history_message(
                if days.is_empty() {
                    history::NO_HISTORY
                } else {
                    ""
                }
                .into(),
            );
            let rows: Vec<HistoryDayUi> = days
                .into_iter()
                .map(|d| {
                    let cells: Vec<HistoryCellUi> = d
                        .cells
                        .into_iter()
                        .map(|c| {
                            let thumb = c.thumb.and_then(|p| slint::Image::load_from_path(&p).ok());
                            HistoryCellUi {
                                prayer: c.prayer.into(),
                                status: c.status.into(),
                                has_thumb: thumb.is_some(),
                                thumb: thumb.unwrap_or_default(),
                            }
                        })
                        .collect();
                    HistoryDayUi {
                        date: d.date.into(),
                        cells: slint::ModelRc::new(slint::VecModel::from(cells)),
                    }
                })
                .collect();
            ui.set_history(slint::ModelRc::new(slint::VecModel::from(rows)));
        }
        Err(e) => {
            log::error!("history load failed: {e}");
            ui.set_history(Default::default());
            ui.set_history_message(history::LOAD_FAILED.into());
        }
    }
}

/// Re-reads the permission state (Home banner and onboarding rows); keeps the last on failure.
fn sync_permissions(ui: &AppWindow, android: &slint::android::AndroidApp) {
    let Some((state, exact_ok, popup)) = shell::permission_state(android) else {
        return;
    };
    ui.set_needs_setup(onboarding::needs_attention(&state, popup));
    let rows: Vec<StepUi> = onboarding::screen_rows(&state, exact_ok, popup)
        .into_iter()
        .map(|r| StepUi {
            key: r.key.into(),
            title: r.title.into(),
            body: r.body.into(),
            done: r.done,
            button: r.button.into(),
        })
        .collect();
    // Unchanged (most ticks): keep the model, so a row being pressed is not rebuilt under it.
    if !ui.get_steps().iter().eq(rows.iter().cloned()) {
        ui.set_steps(slint::ModelRc::new(slint::VecModel::from(rows)));
    }
}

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
    ui.set_editable(matches!(snap.phase, LockPhase::Free));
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
    // Activity resumed (back from a permission dialog or a settings screen): re-read permissions.
    let resumed = Rc::new(Cell::new(true));
    let flag = resumed.clone();
    let listener = move |e: &PollEvent<'_>| {
        if let PollEvent::Main(MainEvent::Resume { .. }) = e {
            flag.set(true);
        }
    };
    if let Err(e) = slint::android::init_with_event_listener(android.clone(), listener) {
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
            let (weak, req, droid) = (ui.as_weak(), requested.clone(), android.clone());
            let (nav_weak, nav_req) = (ui.as_weak(), requested.clone());
            timer.start(
                TimerMode::Repeated,
                Duration::from_millis(a.cfg.ui.tick_ms),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        refresh(&ui, a, req.get());
                        // Permission results arrive by re-reading: after a resume, and every
                        // tick only while the onboarding screen is open.
                        if resumed.take() || ui.get_screen() == Screen::Onboarding {
                            sync_permissions(&ui, &droid);
                        }
                    }
                },
            );
            let installed: Rc<RefCell<Vec<(String, String)>>> = Rc::default();
            let (nav_apps, nav_android) = (installed.clone(), android.clone());
            ui.on_navigate(move |s| {
                nav_req.set(from_slint(s));
                if let Some(ui) = nav_weak.upgrade() {
                    if s == Screen::Settings {
                        ui.set_settings_message("".into());
                        match shell::installed_apps(&nav_android) {
                            Ok(list) => *nav_apps.borrow_mut() = list,
                            Err(_) => ui.set_settings_message(settings_view::LOAD_FAILED.into()),
                        }
                        sync_settings(&ui, a, &nav_apps.borrow());
                    }
                    if s == Screen::History {
                        sync_history(&ui, a);
                    }
                    if matches!(s, Screen::Home | Screen::Onboarding) {
                        sync_permissions(&ui, &nav_android);
                    }
                    refresh(&ui, a, nav_req.get());
                }
            });
            let step = a.cfg.ui.lead_step_minutes;
            let (weak, apps, droid) = (ui.as_weak(), installed.clone(), android.clone());
            ui.on_lead_step(move |i, d| {
                let Some(ui) = weak.upgrade() else { return };
                let r = settings_view::change_lead(&mut a.engine(), i as usize, d, step, a.now());
                finish_change(&ui, a, &droid, &apps.borrow(), r);
            });
            let (weak, apps, droid) = (ui.as_weak(), installed.clone(), android.clone());
            ui.on_set_uzur(move |on| {
                let Some(ui) = weak.upgrade() else { return };
                let r = a.engine().set_uzur(on, a.now());
                finish_change(&ui, a, &droid, &apps.borrow(), r);
            });
            let (weak, apps, droid) = (ui.as_weak(), installed, android.clone());
            ui.on_set_app_locked(move |pkg, locked| {
                let Some(ui) = weak.upgrade() else { return };
                let r = a.engine().set_app_allowed(&pkg, !locked, a.now());
                finish_change(&ui, a, &droid, &apps.borrow(), r);
            });
            let droid = android.clone();
            ui.on_request(move |key| shell::request(&droid, &key));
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
