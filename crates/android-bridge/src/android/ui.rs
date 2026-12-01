//! Slint UI on `android.app.NativeActivity`.
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use slint::android::android_activity::{MainEvent, PollEvent};
use slint::{ComponentHandle, Model, Timer, TimerMode};

use super::{PROMPT_ANSWER, shell};
use crate::app::{App, app};
use crate::history::{self, CellKind as Ck};
use crate::i18n::{K, Loc, device_loc};
use crate::onboarding::{self, Action, Answer, FirstRun, Popup, Progress, StepRow};
use crate::settings_view::{self, LANGUAGES, OWN_PACKAGE};
use crate::view::{self, BackAction, back_action, home_view, lock_view, screen_for};
use crate::{proof, view::HomeState as Hs, view::Phase as Ph};

use prayer_core::{Language, LockPhase, SettingsError};

slint::include_modules!();

fn strings(v: impl Iterator<Item = String>) -> slint::ModelRc<slint::SharedString> {
    let v: Vec<slint::SharedString> = v.map(Into::into).collect();
    slint::ModelRc::new(slint::VecModel::from(v))
}

/// Loads the settings screen from the engine. Not part of `refresh`: replacing the app list
/// every tick would reset its scroll position.
fn sync_settings(ui: &AppWindow, a: &App, installed: &[(String, String)]) {
    let loc = a.loc();
    let e = a.engine();
    let lead = settings_view::lead_rows(&e, loc);
    let uzur = e.settings().map(|s| s.uzur);
    let apps = settings_view::app_rows(&e, installed, OWN_PACKAGE, loc);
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
        set_settings_message(ui, loc, Some(K::SettingsLoadFailed));
    }
}

/// The Settings banner (`None` hides it); a refusal during a lock is information, the rest errors.
fn set_settings_message(ui: &AppWindow, loc: Loc, k: Option<K>) {
    ui.set_settings_message(k.map_or("", |k| loc.t(k)).into());
    ui.set_settings_message_error(k.is_some_and(|k| k != K::SettingsLocked));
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
            set_settings_message(ui, a.loc(), None);
            shell::tick(android);
        }
        Err(e) => set_settings_message(ui, a.loc(), Some(settings_view::settings_message(&e))),
    }
    sync_settings(ui, a, installed);
}

/// Builds the history model on entering the screen (thumbnails are decoded from disk).
fn sync_history(ui: &AppWindow, a: &App) {
    let dir = a.files.join("journal");
    let loc = a.loc();
    // Bound first: a guard in the match scrutinee would hold the Engine mutex while thumbnails decode.
    let r = history::load_history(&mut a.engine(), a.now(), a.cfg.ui.history_days, &dir, loc);
    match r {
        Ok(days) => {
            // An empty history has its own screen state (no error banner).
            ui.set_history_message("".into());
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
                                kind: match c.kind {
                                    Ck::OnTime => CellKind::OnTime,
                                    Ck::Jamak => CellKind::Jamak,
                                    Ck::Uzur => CellKind::Uzur,
                                    Ck::Missed => CellKind::Missed,
                                    Ck::NotYet => CellKind::NotYet,
                                    Ck::Before => CellKind::Before,
                                },
                                label: c.label.into(),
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
            ui.set_history_message(loc.t(K::HistoryLoadFailed).into());
        }
    }
}

/// Permission state: `([accessibility, notifications, location, background location, battery,
/// device admin], exact alarms allowed, Xiaomi pop-up)`.
type Perms = ([bool; 6], bool, Popup);

fn step_models(rows: Vec<StepRow>, primary: Option<&str>) -> Vec<StepUi> {
    rows.into_iter()
        .map(|r| StepUi {
            key: r.key.into(),
            title: r.title.into(),
            body: r.body.into(),
            done: r.done,
            button: r.button.into(),
            summary: r.summary.into(),
            required: r.required,
            primary: Some(r.key) == primary,
        })
        .collect()
}

/// Unchanged (most ticks): keep the model, so a row being pressed is not rebuilt under it.
fn set_if_changed(
    current: slint::ModelRc<StepUi>,
    rows: Vec<StepUi>,
    set: impl FnOnce(slint::ModelRc<StepUi>),
) {
    if !current.iter().eq(rows.iter().cloned()) {
        set(slint::ModelRc::new(slint::VecModel::from(rows)));
    }
}

/// Shows the permission state (Home banner, Settings row, App permissions screen).
fn sync_permissions(ui: &AppWindow, &(state, exact_ok, popup): &Perms, loc: Loc) {
    ui.set_needs_setup(onboarding::needs_attention(&state, popup));
    let (required, recommended) = onboarding::screen_sections(&state, exact_ok, popup, loc);
    ui.set_all_permissions_done(required.iter().chain(&recommended).all(|r| r.done));
    let primary = required.iter().find(|r| !r.done).map(|r| r.key);
    let required = step_models(required, primary);
    let recommended = step_models(recommended, primary);
    set_if_changed(ui.get_steps_required(), required, |m| {
        ui.set_steps_required(m)
    });
    set_if_changed(ui.get_steps_recommended(), recommended, |m| {
        ui.set_steps_recommended(m)
    });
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

/// Static labels and the language choice in `loc`'s language (R1).
fn apply_labels(ui: &AppWindow, a: &App, loc: Loc) {
    let tr = ui.global::<Tr>();
    tr.set_needs_setup(loc.t(K::NeedsSetup).into());
    tr.set_history(loc.t(K::History).into());
    tr.set_settings(loc.t(K::Settings).into());
    tr.set_permissions(loc.t(K::Permissions).into());
    tr.set_back(loc.t(K::Back).into());
    tr.set_done(loc.t(K::Done).into());
    tr.set_open_app_info(loc.t(K::OpenAppInfo).into());
    tr.set_take_photo(loc.t(K::TakePhoto).into());
    tr.set_self_choice(loc.t(K::SelfChoice).into());
    tr.set_waiting_location(loc.t(K::WaitingLocation).into());
    tr.set_allow_location(loc.t(K::AllowLocation).into());
    tr.set_loading_schedule(loc.t(K::LoadingSchedule).into());
    tr.set_lead_header(loc.t(K::LeadHeader).into());
    tr.set_uzur_mode(loc.t(K::UzurMode).into());
    tr.set_uzur_help(loc.t(K::UzurHelp).into());
    tr.set_locked_apps(loc.t(K::LockedApps).into());
    tr.set_language_header(loc.t(K::LanguageHeader).into());
    tr.set_settings_locked(loc.t(K::SettingsLocked).into());
    tr.set_decrease(loc.t(K::Decrease).into());
    tr.set_increase(loc.t(K::Increase).into());
    tr.set_perms_complete(loc.t(K::PermsComplete).into());
    tr.set_perms_needed(loc.t(K::PermsNeeded).into());
    tr.set_perms_required(loc.t(K::PermsRequired).into());
    tr.set_perms_recommended(loc.t(K::PermsRecommended).into());
    tr.set_all_permissions_done(loc.t(K::AllPermissionsDone).into());
    tr.set_no_history(loc.t(K::NoHistory).into());
    tr.set_history_empty_body(loc.t(K::HistoryEmptyBody).into());
    tr.set_on_time(loc.t(K::OnTime).into());
    tr.set_jamak(loc.t(K::Jamak).into());
    tr.set_uzur(loc.t(K::Uzur).into());
    tr.set_missed(loc.t(K::Missed).into());
    tr.set_not_yet(loc.t(K::NotYet).into());
    tr.set_prayer_names(strings(
        prayer_core::Prayer::ALL
            .iter()
            .map(|&p| loc.prayer(p).to_string()),
    ));
    tr.set_languages(strings(
        LANGUAGES.iter().map(|&(_, k)| loc.t(k).to_string()),
    ));
    let chosen = a.language();
    let index = LANGUAGES
        .iter()
        .position(|&(l, _)| l == chosen)
        .unwrap_or(0);
    ui.set_language(index as i32);
}

/// `<files>/first_run`: the persisted first-run progress (R3).
fn progress_path(a: &App) -> PathBuf {
    a.files.join("first_run")
}

fn save_progress(path: &Path, p: &Progress) {
    if let Err(e) = std::fs::write(path, p.encode()) {
        log::warn!("first-run progress not saved: {e}");
    }
}

/// One first-run step (R3): settle the pop-up answer and a return from the system, then
/// open the next system dialog or pop-up (only on Home, never during a lock).
fn drive_first_run(
    first: &mut FirstRun,
    perms: &Perms,
    events: (bool, Option<Answer>),
    on_home: bool,
    android: &slint::android::AndroidApp,
    a: &App,
) {
    let (resumed, answer) = events;
    let &(state, exact_ok, popup) = perms;
    let before = first.progress;
    let missing = onboarding::missing(&state, exact_ok, popup);
    if let Some(answer) = answer {
        first.answered(answer);
    }
    if resumed {
        first.resumed(&missing);
    }
    if on_home {
        match first.next(&missing) {
            Some(Action::Request(s)) => {
                log::info!("first run: {}", s.key());
                shell::request(android, s.key());
            }
            Some(Action::Prompt(s)) => {
                if let Some(p) = onboarding::prompt(s, popup, a.loc()) {
                    log::info!("first run: prompt {}", s.key());
                    shell::prompt(android, s.key(), &p);
                }
            }
            None => {}
        }
    }
    if first.progress != before {
        save_progress(&progress_path(a), &first.progress);
    }
}

/// Seconds for a Slint countdown; -1 hides it.
fn secs_or_none(s: Option<i64>) -> i32 {
    s.map_or(-1, |s| i32::try_from(s).unwrap_or(i32::MAX))
}

/// Keeps the last screen when the snapshot fails.
fn refresh(ui: &AppWindow, a: &App, requested: view::Screen) {
    let now = a.now();
    let loc = a.loc();
    let snap = a.engine().snapshot(now);
    let snap = match snap {
        Ok(s) => s,
        Err(e) => return log::error!("snapshot failed: {e}"),
    };
    let soon = chrono::Duration::minutes(a.cfg.ui.lock_soon_mins);
    let h = home_view(&snap, now, a.uzur(), soon, loc);
    ui.set_home_state(match h.state {
        Hs::NoLocation => HomeState::NoLocation,
        Hs::Loading => HomeState::Loading,
        Hs::Ready => HomeState::Ready,
    });
    ui.set_place(h.place.into());
    let rows: Vec<PrayerRow> = h
        .rows
        .into_iter()
        .map(|r| PrayerRow {
            name: r.name.into(),
            time: r.time.into(),
            passed: r.passed,
            next: r.next,
            a11y: r.a11y.into(),
        })
        .collect();
    // Unchanged (all but five times a day): keep the model.
    if !ui.get_times().iter().eq(rows.iter().cloned()) {
        ui.set_times(slint::ModelRc::new(slint::VecModel::from(rows)));
    }
    ui.set_now_index(h.now_index as i32);
    ui.set_next_line(h.next_line.into());
    ui.set_countdown_s(secs_or_none(h.countdown_s));
    ui.set_countdown_a11y(h.countdown_a11y.into());
    ui.set_lock_line(h.lock_line.into());
    ui.set_lock_in_s(secs_or_none(h.lock_in_s));
    ui.set_lock_in_a11y(h.lock_in_a11y.into());
    ui.set_phase(match h.phase {
        Ph::Free => Phase::Free,
        Ph::Soon => Phase::Soon,
        Ph::Locked => Phase::Locked,
        Ph::Uzur => Phase::Uzur,
        Ph::NoLock => Phase::NoLock,
    });
    ui.set_phase_label(h.phase_label.into());
    ui.set_confirmation(a.home_confirmation(loc, now).into());
    ui.set_editable(matches!(snap.phase, LockPhase::Free));
    ui.set_screen(to_slint(screen_for(&snap.phase, requested)));
    match lock_view(&snap, now, loc) {
        Some(v) => {
            ui.set_lock_title(v.title.into());
            ui.set_lock_subtitle(v.subtitle.into());
            ui.set_until_start_s(secs_or_none(v.until_start_s));
            ui.set_until_start_a11y(v.until_start_a11y.into());
            ui.set_proof_enabled(v.proof_enabled);
            ui.set_proof_opens_at(v.proof_opens_at.into());
            ui.set_jamak_label(v.jamak_label.unwrap_or_default().into());
            let note = a.proof_message(now);
            ui.set_message(note.map_or("", |k| loc.t(k)).into());
            ui.set_message_error(note.is_some_and(proof::is_error));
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
    shell::sync_device(&android);
    match app() {
        None => {
            ui.set_home_state(HomeState::Loading);
            ui.set_place(device_loc(Language::System).t(K::NoApp).into());
        }
        Some(a) => {
            let installed: Rc<RefCell<Vec<(String, String)>>> = Rc::default();
            let requested = Rc::new(Cell::new(view::Screen::Home));
            let progress = std::fs::read_to_string(progress_path(a)).unwrap_or_default();
            let first = Rc::new(RefCell::new(FirstRun::new(Progress::parse(&progress))));
            let shown_loc: Rc<Cell<Option<Loc>>> = Rc::default();
            // Labels and screens with text built once (settings, history) follow `a.loc()`.
            let relocalize = {
                let (weak, apps, shown) = (ui.as_weak(), installed.clone(), shown_loc.clone());
                Rc::new(move || {
                    let Some(ui) = weak.upgrade() else {
                        return false;
                    };
                    let loc = a.loc();
                    if shown.get() == Some(loc) {
                        return false;
                    }
                    shown.set(Some(loc));
                    apply_labels(&ui, a, loc);
                    match ui.get_screen() {
                        Screen::Settings => sync_settings(&ui, a, &apps.borrow()),
                        Screen::History => sync_history(&ui, a),
                        _ => {}
                    }
                    true
                })
            };
            relocalize();
            refresh(&ui, a, requested.get());
            let (weak, req, droid, relabel) = (
                ui.as_weak(),
                requested.clone(),
                android.clone(),
                relocalize.clone(),
            );
            let (first_tick, was_locked) = (first.clone(), Cell::new(false));
            let was_dark = Cell::new(ui.global::<Theme>().get_dark());
            // Permissions could not be read on the last tick: read again (events kept).
            let reread = Cell::new(false);
            timer.start(
                TimerMode::Repeated,
                Duration::from_millis(a.cfg.ui.tick_ms),
                move || {
                    let Some(ui) = weak.upgrade() else { return };
                    // System language or 12/24-hour setting may have changed (R2: every tick).
                    shell::sync_device(&droid);
                    let relabelled = relabel();
                    if relabelled {
                        // The notification shows clock times too (12/24-hour or system language changed).
                        shell::tick(&droid);
                    }
                    refresh(&ui, a, req.get());
                    let locked = ui.get_screen() == Screen::Lock;
                    let mut first = first_tick.borrow_mut();
                    // The lock screen is never hidden behind a pop-up. After a light/dark switch
                    // (no Activity restart) the pop-up keeps its old theme: ask it again.
                    let dark = ui.global::<Theme>().get_dark();
                    let theme_switched = was_dark.replace(dark) != dark;
                    if (locked || theme_switched) && first.prompting().is_some() {
                        shell::dismiss_prompt(&droid);
                        first.interrupted();
                        reread.set(true);
                    }
                    let unlocked = was_locked.replace(locked) && !locked;
                    let answer = PROMPT_ANSWER
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .take();
                    let resumed_now = resumed.take();
                    // Permission results arrive by re-reading: after a resume or a pop-up
                    // answer, when a lock ends, and every tick while the onboarding screen is open.
                    if resumed_now
                        || answer.is_some()
                        || unlocked
                        || relabelled
                        || reread.take()
                        || ui.get_screen() == Screen::Onboarding
                    {
                        let Some(perms) = shell::permission_state(&droid) else {
                            // Not lost: the resume and the answer are handled on the next tick.
                            resumed.set(resumed.get() || resumed_now);
                            if answer.is_some() {
                                *PROMPT_ANSWER.lock().unwrap_or_else(|p| p.into_inner()) = answer;
                            }
                            reread.set(true);
                            return;
                        };
                        sync_permissions(&ui, &perms, a.loc());
                        let on_home = ui.get_screen() == Screen::Home;
                        drive_first_run(
                            &mut first,
                            &perms,
                            (resumed_now, answer),
                            on_home,
                            &droid,
                            a,
                        );
                    }
                },
            );
            // Where App permissions was opened from: Back returns there.
            let opened_from = Rc::new(Cell::new(view::Screen::Home));
            let (nav_weak, nav_req, nav_first) = (ui.as_weak(), requested.clone(), first);
            let (nav_apps, nav_android, nav_from) =
                (installed.clone(), android.clone(), opened_from.clone());
            ui.on_navigate(move |s| {
                if s == Screen::Onboarding {
                    nav_from.set(nav_req.get());
                }
                nav_req.set(from_slint(s));
                if let Some(ui) = nav_weak.upgrade() {
                    if s == Screen::Settings {
                        set_settings_message(&ui, a.loc(), None);
                        match shell::installed_apps(&nav_android) {
                            Ok(list) => *nav_apps.borrow_mut() = list,
                            Err(_) => {
                                set_settings_message(&ui, a.loc(), Some(K::SettingsLoadFailed))
                            }
                        }
                        sync_settings(&ui, a, &nav_apps.borrow());
                    }
                    if s == Screen::History {
                        sync_history(&ui, a);
                    }
                    let perms = if matches!(s, Screen::Home | Screen::Onboarding | Screen::Settings)
                    {
                        shell::permission_state(&nav_android)
                    } else {
                        None
                    };
                    if let Some(p) = &perms {
                        sync_permissions(&ui, p, a.loc());
                    }
                    refresh(&ui, a, nav_req.get());
                    // A step settled while another screen was open continues on Home (never
                    // over the lock screen: `refresh` has routed a lock there).
                    if let Some(p) = &perms
                        && ui.get_screen() == Screen::Home
                    {
                        let mut first = nav_first.borrow_mut();
                        drive_first_run(&mut first, p, (false, None), true, &nav_android, a);
                    }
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
                let r = a.set_uzur(on, a.now());
                finish_change(&ui, a, &droid, &apps.borrow(), r);
            });
            let (weak, apps, droid) = (ui.as_weak(), installed.clone(), android.clone());
            ui.on_set_app_locked(move |pkg, locked| {
                let Some(ui) = weak.upgrade() else { return };
                let r = a.engine().set_app_allowed(&pkg, !locked, a.now());
                finish_change(&ui, a, &droid, &apps.borrow(), r);
            });
            let (weak, apps, droid) = (ui.as_weak(), installed, android.clone());
            ui.on_set_language(move |i| {
                let Some(ui) = weak.upgrade() else { return };
                let Some(&(l, _)) = LANGUAGES.get(i as usize) else {
                    return;
                };
                let r = a.set_language(l, a.now());
                log::info!("language -> {l:?}");
                // The choice moves even when the shown language stays (English on an English system).
                if r.is_ok() {
                    ui.set_language(i);
                }
                // Labels, rows and the notification switch now, not on the next tick.
                relocalize();
                if let Some(perms) = shell::permission_state(&droid) {
                    sync_permissions(&ui, &perms, a.loc());
                }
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
                match back_action(from_slint(ui.get_screen()), opened_from.get()) {
                    BackAction::Consume => true,
                    BackAction::GoTo(s) => {
                        // Same path as a tap (re-syncs Settings, permissions).
                        ui.invoke_navigate(to_slint(s));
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
