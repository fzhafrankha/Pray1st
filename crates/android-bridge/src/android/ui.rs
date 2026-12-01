//! Slint UI on `android.app.NativeActivity`.
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use slint::android::android_activity::{MainEvent, PollEvent};
use slint::{ComponentHandle, Model, Timer, TimerMode};

use super::{PROOF_REQUEST, shell};
use crate::app::{App, Receipt, app};
use crate::history::{self, CellKind as Ck};
use crate::i18n::{K, Loc, device_loc};
use crate::onboarding::{self, FirstRun, Page, Popup, Progress, StepRow};
use crate::settings_view::{self, LANGUAGES, OWN_PACKAGE};
use crate::view::{
    self, BackAction, Guard, GuardWatch, NoticeKind, back_action, home_view, lock_notice,
    lock_view, proof_view, screen_for,
};
use crate::{view::HomeState as Hs, view::Phase as Ph};

use pray1st_core::{Language, LockPhase, SettingsError};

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
    let apps = settings_view::app_rows(&e, installed, OWN_PACKAGE, loc)
        .map(|rows| settings_view::filter_rows(rows, &ui.get_app_query()));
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
                                detail: c.detail.into(),
                                kind: match c.kind {
                                    Ck::OnTime => CellKind::OnTime,
                                    Ck::Jamak => CellKind::Jamak,
                                    Ck::Uzur => CellKind::Uzur,
                                    Ck::Missed => CellKind::Missed,
                                    Ck::NotYet => CellKind::NotYet,
                                    Ck::Before => CellKind::Before,
                                },
                                status: c.status.into(),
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
    let [accessibility, _, location, _, battery, _] = state;
    ui.set_guard_enabled(accessibility);
    ui.set_location_granted(location);
    ui.set_battery_ok(battery);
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
        view::Screen::Rules => Screen::Rules,
        view::Screen::Setup => Screen::Setup,
        view::Screen::Proof => Screen::Proof,
        view::Screen::Uzur => Screen::Uzur,
    }
}

fn from_slint(s: Screen) -> view::Screen {
    match s {
        Screen::Home => view::Screen::Home,
        Screen::Lock => view::Screen::Lock,
        Screen::Settings => view::Screen::Settings,
        Screen::History => view::Screen::History,
        Screen::Onboarding => view::Screen::Onboarding,
        Screen::Rules => view::Screen::Rules,
        Screen::Setup => view::Screen::Setup,
        Screen::Proof => view::Screen::Proof,
        Screen::Uzur => view::Screen::Uzur,
    }
}

/// Static labels and the language choice in `loc`'s language (R1). Overlines are uppercased here.
fn apply_labels(ui: &AppWindow, a: &App, loc: Loc) {
    let tr = ui.global::<Tr>();
    let t = |k| slint::SharedString::from(loc.t(k));
    let up = |k: K| slint::SharedString::from(loc.t(k).to_uppercase());
    tr.set_app_name(t(K::AppName));
    tr.set_home_tab(t(K::HomeTab));
    tr.set_history(t(K::History));
    tr.set_settings(t(K::Settings));
    tr.set_back(t(K::Back));
    tr.set_greeting(t(K::Greeting));
    tr.set_next_overline(up(K::NextOverline));
    tr.set_schedule_title(t(K::ScheduleTitle));
    tr.set_guard_on(t(K::GuardOn));
    tr.set_reachable_title(t(K::ReachableTitle));
    tr.set_reachable_body(t(K::ReachableBody));
    tr.set_offline_title(t(K::OfflineTitle));
    tr.set_offline_body(t(K::OfflineBody));
    tr.set_recorded_title(t(K::RecordedTitle));
    tr.set_proof_title(t(K::ProofTitle));
    tr.set_proof_accepted(t(K::ProofAccepted));
    tr.set_proof_unlocked(t(K::ProofUnlocked));
    tr.set_proof_home(t(K::ProofHome));
    tr.set_proof_history(t(K::ProofHistory));
    tr.set_loading_schedule(t(K::LoadingSchedule));
    tr.set_needs_setup(t(K::NeedsSetup));
    tr.set_app_overline(up(K::AppName));
    tr.set_schedule_header(t(K::ScheduleHeader));
    tr.set_waiting_location(t(K::WaitingLocation));
    tr.set_allow_location(t(K::AllowLocation));
    tr.set_location_hint(t(K::LocationHint));
    tr.set_location_button(t(K::LocButton));
    tr.set_location_privacy_title(t(K::LocationPrivacyTitle));
    tr.set_location_privacy_body(t(K::LocationPrivacyBody));
    tr.set_location_footnote(t(K::LocationFootnote));
    tr.set_guard_off_title(t(K::GuardOffTitle));
    tr.set_guard_off_body(t(K::GuardOffBody));
    tr.set_guard_off_button(t(K::GuardOffButton));
    tr.set_guard_off_footnote(t(K::GuardOffFootnote));
    tr.set_battery_title(t(K::KeepRunningTitle));
    tr.set_battery_body(t(K::KeepRunningBody));
    tr.set_battery_button(t(K::KeepRunningButton));
    tr.set_guard_off_schedule(t(K::GuardOffSchedule));
    tr.set_guard_off_a11y(t(K::GuardOffA11y));
    tr.set_lock_overline(up(K::LockOverline));
    tr.set_lock_header(t(K::LockHeader));
    tr.set_lock_before_title(t(K::LockBeforeTitle));
    tr.set_lock_before_body(t(K::LockBeforeBody));
    tr.set_lock_after_title(t(K::LockAfterTitle));
    tr.set_lock_after_body(t(K::LockAfterBody));
    tr.set_prayer_time_in(t(K::PrayerTimeIn));
    tr.set_take_photo(t(K::TakePhoto));
    tr.set_essentials_allowed(t(K::EssentialsAllowed));
    tr.set_photo_never_sent(t(K::PhotoNeverSent));
    tr.set_history_overline(up(K::HistoryOverline));
    tr.set_history_title(t(K::HistoryTitle));
    tr.set_history_range(loc.f(K::HistoryRange, &[&a.cfg.ui.history_days]).into());
    tr.set_history_local(t(K::HistoryLocal));
    tr.set_history_footnote(t(K::HistoryFootnote));
    tr.set_no_history(t(K::NoHistory));
    tr.set_history_empty_body(t(K::HistoryEmptyBody));
    tr.set_on_time(t(K::OnTime));
    tr.set_jamak(t(K::Jamak));
    tr.set_uzur(t(K::Uzur));
    tr.set_missed(t(K::Missed));
    tr.set_not_yet(t(K::NotYet));
    tr.set_settings_overline(up(K::SettingsOverline));
    tr.set_lead_header(t(K::LeadHeader));
    tr.set_lead_help(
        loc.f(K::LeadHelp, &[&a.core_cfg.lock.max_lead_minutes])
            .into(),
    );
    tr.set_uzur_mode(t(K::UzurMode));
    tr.set_uzur_help(t(K::UzurHelp));
    tr.set_uzur_on_overline(up(K::UzurOnOverline));
    tr.set_uzur_on_title(t(K::UzurOnTitle));
    tr.set_uzur_on_body(t(K::UzurOnBody));
    tr.set_uzur_on(t(K::UzurOnOverline));
    tr.set_uzur_overline(up(K::UzurOverline));
    tr.set_uzur_changes_title(t(K::UzurChangesTitle));
    tr.set_uzur_change1(t(K::UzurChange1));
    tr.set_uzur_change2(t(K::UzurChange2));
    tr.set_uzur_change3(t(K::UzurChange3));
    tr.set_uzur_changes_note(t(K::UzurChangesNote));
    tr.set_uzur_off(t(K::UzurOff));
    tr.set_uzur_off_note(t(K::UzurOffNote));
    tr.set_app_rules(t(K::AppRules));
    tr.set_app_rules_help(t(K::AppRulesHelp));
    tr.set_perms_all_on(t(K::PermsAllOn));
    tr.set_perms_incomplete(t(K::PermsIncomplete));
    tr.set_perms_manage(t(K::PermsManage));
    tr.set_language_header(t(K::LanguageHeader));
    tr.set_settings_locked(t(K::SettingsLocked));
    tr.set_decrease(t(K::Decrease));
    tr.set_increase(t(K::Increase));
    tr.set_rules_overline(up(K::RulesOverline));
    tr.set_rules_intro(t(K::RulesIntro));
    tr.set_fixed_locked(t(K::FixedLocked));
    tr.set_fixed_allowed(t(K::FixedAllowed));
    tr.set_system_title(t(K::SystemTitle));
    tr.set_system_body(t(K::SystemBody));
    tr.set_search_apps(t(K::SearchApps));
    tr.set_no_app_match(t(K::NoAppMatch));
    tr.set_permissions(t(K::Permissions));
    tr.set_perms_overline(up(K::Permissions));
    tr.set_perms_title(t(K::PermsTitle));
    tr.set_perms_intro(t(K::PermsIntro));
    tr.set_perms_required(up(K::PermsRequired));
    tr.set_perms_recommended(up(K::PermsRecommended));
    tr.set_all_permissions_done(t(K::AllPermissionsDone));
    tr.set_done(t(K::Done));
    tr.set_open_app_info(t(K::OpenAppInfo));
    tr.set_welcome_overline(up(K::WelcomeOverline));
    tr.set_welcome_hero(t(K::WelcomeHero));
    tr.set_welcome_body(t(K::WelcomeBody));
    tr.set_welcome_point1(t(K::WelcomePoint1));
    tr.set_welcome_point1_body(t(K::WelcomePoint1Body));
    tr.set_welcome_point2(t(K::WelcomePoint2));
    tr.set_welcome_point2_body(
        loc.f(
            K::WelcomePoint2Body,
            &[&a.core_cfg.lock.default_lead_minutes],
        )
        .into(),
    );
    tr.set_welcome_point3(t(K::WelcomePoint3));
    tr.set_welcome_point3_body(t(K::WelcomePoint3Body));
    tr.set_welcome_start(t(K::WelcomeStart));
    tr.set_welcome_footnote(t(K::WelcomeFootnote));
    tr.set_a11y_title(t(K::A11yTitle));
    tr.set_a11y_button(t(K::A11yButton));
    tr.set_disclosure_headline(t(K::DisclosureHeadline));
    tr.set_disclosure_use(t(K::DisclosureUse));
    tr.set_disclosure_no_read(t(K::DisclosureNoRead));
    tr.set_disclosure_restricted(t(K::DisclosureRestricted));
    tr.set_disclosure_scope_title(t(K::DisclosureScopeTitle));
    tr.set_disclosure_scope_body(t(K::DisclosureScopeBody));
    tr.set_skip_for_now(t(K::SkipForNow));
    tr.set_next_step(t(K::Continue));
    tr.set_extra_title(t(K::ExtraTitle));
    tr.set_extra_done(t(K::ExtraDone));
    tr.set_extra_footnote(t(K::ExtraFootnote));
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

/// Shows the current setup page (Figma 01–04): its overline and cards.
fn sync_setup(ui: &AppWindow, first: &FirstRun, &(state, exact_ok, popup): &Perms, loc: Loc) {
    let Some(page) = first.page() else { return };
    ui.set_setup_page(match page {
        Page::Welcome => SetupPage::Welcome,
        Page::Disclosure => SetupPage::Disclosure,
        Page::Main => SetupPage::Main,
        Page::Extra => SetupPage::Extra,
    });
    let (n, of) = first.step_of();
    ui.set_setup_overline(loc.f(K::SetupStep, &[&n, &of]).to_uppercase().into());
    // The page's own button is its one primary action.
    let rows = step_models(
        onboarding::page_rows(page, &state, exact_ok, popup, loc),
        None,
    );
    set_if_changed(ui.get_setup_steps(), rows, |m| ui.set_setup_steps(m));
}

/// Settles a return from the system and starts the session's setup on Home (never over the
/// lock screen); the screen to request when it starts or ends.
fn drive_setup(
    first: &mut FirstRun,
    perms: &Perms,
    resumed: bool,
    on_home: bool,
    a: &App,
) -> Option<view::Screen> {
    let &(state, exact_ok, popup) = perms;
    let before = first.progress;
    let missing = onboarding::missing(&state, exact_ok, popup);
    let mut go = None;
    if resumed && first.resumed(&missing) && first.page().is_none() {
        go = Some(view::Screen::Home);
    }
    if on_home && let Some(p) = first.start(&missing) {
        log::info!("setup: {p:?}");
        go = Some(view::Screen::Setup);
    }
    if first.progress != before {
        save_progress(&progress_path(a), &first.progress);
    }
    go
}

/// Fills the "Proof accepted" screen (Figma 11) from `r`.
fn show_proof(ui: &AppWindow, a: &App, r: &Receipt) {
    let now = a.now();
    let snap = a.engine().snapshot(now);
    let Ok(snap) = snap.inspect_err(|e| log::error!("proof snapshot failed: {e}")) else {
        return;
    };
    let v = proof_view(r.key, r.at, r.jamak, &snap, now, a.loc());
    ui.set_proof_overline(v.overline.into());
    ui.set_proof_when(v.when.into());
    ui.set_proof_statuses(v.statuses.into());
    ui.set_proof_next(v.next.into());
    ui.set_proof_next_lock(v.next_lock.into());
    let photo = r.photo.as_ref().map(|p| {
        let px = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
            p.as_raw(),
            p.width(),
            p.height(),
        );
        slint::Image::from_rgb8(px)
    });
    ui.set_proof_has_photo(photo.is_some());
    ui.set_proof_photo(photo.unwrap_or_default());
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
    // Today's records (one small query): the status beside each prayer on Home.
    let records = match &snap.today {
        Some(d) => a.engine().store().records_between(d.date, d.date),
        None => Ok(Vec::new()),
    };
    let records = records.unwrap_or_else(|e| {
        log::warn!("today's records failed: {e}");
        Vec::new()
    });
    let h = home_view(&snap, now, a.uzur(), soon, &records, loc);
    ui.set_home_state(match h.state {
        Hs::NoLocation => HomeState::NoLocation,
        Hs::Loading => HomeState::Loading,
        Hs::Ready => HomeState::Ready,
    });
    ui.set_date_line(h.date_line.into());
    ui.set_place(h.place.into());
    ui.set_source(h.source.into());
    ui.set_offline(h.offline);
    let rows: Vec<PrayerRow> = h
        .rows
        .into_iter()
        .map(|r| PrayerRow {
            name: r.name.into(),
            time: r.time.into(),
            next: r.next,
            status: r.status.into(),
            done: r.done,
            a11y: r.a11y.into(),
        })
        .collect();
    // Unchanged (most ticks): keep the model.
    if !ui.get_times().iter().eq(rows.iter().cloned()) {
        ui.set_times(slint::ModelRc::new(slint::VecModel::from(rows)));
    }
    ui.set_next_name(h.next_name.into());
    ui.set_next_time(h.next_time.into());
    ui.set_countdown_s(secs_or_none(h.countdown_s));
    ui.set_countdown_a11y(h.countdown_a11y.into());
    ui.set_lock_line(h.lock_line.into());
    ui.set_sunrise_line(h.sunrise_line.into());
    ui.set_phase(match h.phase {
        Ph::Free => Phase::Free,
        Ph::Soon => Phase::Soon,
        Ph::Locked => Phase::Locked,
        Ph::Uzur => Phase::Uzur,
        Ph::NoLock => Phase::NoLock,
    });
    ui.set_editable(matches!(snap.phase, LockPhase::Free));
    ui.set_screen(to_slint(screen_for(&snap.phase, requested)));
    if let LockPhase::Locked { key, .. } = &snap.phase
        && a.enter_lock(*key)
    {
        // Another prayer's lock: its jamak choice starts unticked.
        ui.set_jamak(false);
    }
    match lock_view(&snap, now, loc) {
        Some(v) => {
            ui.set_lock_title(v.title.into());
            ui.set_lock_subtitle(v.subtitle.into());
            ui.set_until_start_s(secs_or_none(v.until_start_s));
            ui.set_until_start_a11y(v.until_start_a11y.into());
            ui.set_proof_enabled(v.proof_enabled);
            ui.set_proof_opens_at(v.proof_opens_at.into());
            ui.set_jamak_label(v.jamak_label.unwrap_or_default().into());
            ui.set_jamak_note(v.jamak_note.into());
            ui.set_window_end(v.window_end.into());
            match a.proof_message(now).map(|k| lock_notice(k, loc)) {
                Some(n) => {
                    ui.set_notice(match n.kind {
                        NoticeKind::Info => LockNotice::Info,
                        NoticeKind::Error => LockNotice::Error,
                        NoticeKind::Timeout => LockNotice::Timeout,
                    });
                    ui.set_notice_title(n.title.into());
                    ui.set_notice_text(n.text.into());
                    ui.set_notice_hint(n.hint.into());
                }
                None => ui.set_notice(LockNotice::None),
            }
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
            // The last permission read (setup pages and the guard state use it between reads).
            let perms: Rc<Cell<Option<Perms>>> = Rc::default();
            // The accepted proof on the "Proof accepted" screen (dropped when it is left).
            let receipt: Rc<RefCell<Option<Receipt>>> = Rc::default();
            let shown_loc: Rc<Cell<Option<Loc>>> = Rc::default();
            // Labels and screens with text built once (settings, history) follow `a.loc()`.
            let relocalize = {
                let (weak, apps, shown) = (ui.as_weak(), installed.clone(), shown_loc.clone());
                let (first, perms, receipt) = (first.clone(), perms.clone(), receipt.clone());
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
                        Screen::Settings | Screen::Rules | Screen::Uzur => {
                            sync_settings(&ui, a, &apps.borrow())
                        }
                        Screen::History => sync_history(&ui, a),
                        Screen::Setup => {
                            if let Some(p) = perms.get() {
                                sync_setup(&ui, &first.borrow(), &p, loc);
                            }
                        }
                        Screen::Proof => {
                            if let Some(r) = receipt.borrow().as_ref() {
                                show_proof(&ui, a, r);
                            }
                        }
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
            let (first_tick, perms_tick, receipt_tick) =
                (first.clone(), perms.clone(), receipt.clone());
            let was_locked = Cell::new(false);
            let was_running = Cell::new(None);
            let guard = RefCell::new(GuardWatch::default());
            let grace = chrono::Duration::seconds(a.cfg.guard.unbound_grace_secs);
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
                    // An accepted photo opens "Proof accepted" (once).
                    if let Some(r) = a.take_receipt() {
                        show_proof(&ui, a, &r);
                        *receipt_tick.borrow_mut() = Some(r);
                        req.set(view::Screen::Proof);
                    }
                    refresh(&ui, a, req.get());
                    // The notification's "Buka untuk mengambil foto": take the photo at once
                    // unless there is a jamak choice to make first.
                    if PROOF_REQUEST.swap(false, Ordering::SeqCst)
                        && ui.get_screen() == Screen::Lock
                        && ui.get_proof_enabled()
                        && ui.get_jamak_label().is_empty()
                    {
                        log::info!("proof requested from the notification");
                        ui.invoke_take_photo(false);
                    }
                    // Q7: "Penjaga aktif" only while the service is bound; a switched-on guard
                    // that is not running warns after the grace period.
                    let running = shell::guard_running(&droid);
                    // Bound or unbound since the last tick: the switch may have moved too.
                    if running.is_some() && was_running.replace(running) != running {
                        reread.set(true);
                    }
                    let (active, off) = match (perms_tick.get(), running) {
                        (Some((state, ..)), Some(running)) => {
                            let g = guard.borrow_mut().update(state[0], running, a.now(), grace);
                            (g == Guard::Active, g == Guard::Off)
                        }
                        _ => (false, false),
                    };
                    ui.set_guard_active(active);
                    ui.set_guard_off(off);
                    let locked = ui.get_screen() == Screen::Lock;
                    let unlocked = was_locked.replace(locked) && !locked;
                    let resumed_now = resumed.take();
                    // Permission results arrive by re-reading: after a resume, when a lock ends,
                    // and every tick while App permissions or a setup page is open.
                    let screen = ui.get_screen();
                    if resumed_now
                        || unlocked
                        || relabelled
                        || reread.take()
                        || screen == Screen::Onboarding
                        || screen == Screen::Setup
                    {
                        let Some(p) = shell::permission_state(&droid) else {
                            // Not lost: the resume is handled on the next tick.
                            resumed.set(resumed.get() || resumed_now);
                            reread.set(true);
                            return;
                        };
                        perms_tick.set(Some(p));
                        sync_permissions(&ui, &p, a.loc());
                        let mut first = first_tick.borrow_mut();
                        let on_home = ui.get_screen() == Screen::Home;
                        if let Some(go) = drive_setup(&mut first, &p, resumed_now, on_home, a) {
                            req.set(go);
                            refresh(&ui, a, go);
                        }
                        if ui.get_screen() == Screen::Setup {
                            sync_setup(&ui, &first, &p, a.loc());
                        }
                    }
                },
            );
            // Where App permissions was opened from: Back returns there.
            let opened_from = Rc::new(Cell::new(view::Screen::Home));
            let (nav_weak, nav_req, nav_first) = (ui.as_weak(), requested.clone(), first.clone());
            let (nav_apps, nav_android, nav_from) =
                (installed.clone(), android.clone(), opened_from.clone());
            let (nav_perms, nav_receipt) = (perms.clone(), receipt);
            ui.on_navigate(move |s| {
                if s == Screen::Onboarding {
                    nav_from.set(nav_req.get());
                }
                if s != Screen::Proof {
                    nav_receipt.borrow_mut().take();
                }
                nav_req.set(from_slint(s));
                if let Some(ui) = nav_weak.upgrade() {
                    if s == Screen::Rules {
                        ui.set_app_query("".into());
                    }
                    if s == Screen::Settings || s == Screen::Rules {
                        set_settings_message(&ui, a.loc(), None);
                        match shell::installed_apps(&nav_android) {
                            Ok(list) => *nav_apps.borrow_mut() = list,
                            Err(_) => {
                                set_settings_message(&ui, a.loc(), Some(K::SettingsLoadFailed))
                            }
                        }
                    }
                    if matches!(s, Screen::Settings | Screen::Rules | Screen::Uzur) {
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
                        nav_perms.set(Some(*p));
                        sync_permissions(&ui, p, a.loc());
                    }
                    refresh(&ui, a, nav_req.get());
                    // The session's setup starts on Home (never over the lock screen:
                    // `refresh` has routed a lock there).
                    if let Some(p) = &perms
                        && ui.get_screen() == Screen::Home
                    {
                        let mut first = nav_first.borrow_mut();
                        if let Some(go) = drive_setup(&mut first, p, false, true, a) {
                            nav_req.set(go);
                            refresh(&ui, a, go);
                            sync_setup(&ui, &first, p, a.loc());
                        }
                    }
                }
            });
            // The setup page's own button: next page, Home after the last one.
            let (weak, droid, setup_first, setup_perms) =
                (ui.as_weak(), android.clone(), first.clone(), perms.clone());
            ui.on_setup_next(move || {
                let Some(ui) = weak.upgrade() else { return };
                let Some(p) = shell::permission_state(&droid).or(setup_perms.get()) else {
                    return;
                };
                setup_perms.set(Some(p));
                let (state, exact_ok, popup) = p;
                let mut first = setup_first.borrow_mut();
                let next = first.advance(&onboarding::missing(&state, exact_ok, popup));
                save_progress(&progress_path(a), &first.progress);
                log::info!("setup: next -> {next:?}");
                match next {
                    Some(_) => sync_setup(&ui, &first, &p, a.loc()),
                    None => {
                        drop(first);
                        ui.invoke_navigate(Screen::Home);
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
                let ok = r.is_ok();
                finish_change(&ui, a, &droid, &apps.borrow(), r);
                // Turned on in Settings: its screen (Figma 15); turned off there: back.
                if ok && on && ui.get_screen() == Screen::Settings {
                    ui.invoke_navigate(Screen::Uzur);
                } else if ok && !on && ui.get_screen() == Screen::Uzur {
                    ui.invoke_navigate(Screen::Settings);
                }
            });
            let (weak, apps, droid) = (ui.as_weak(), installed.clone(), android.clone());
            ui.on_set_app_locked(move |pkg, locked| {
                let Some(ui) = weak.upgrade() else { return };
                let r = a.engine().set_app_allowed(&pkg, !locked, a.now());
                finish_change(&ui, a, &droid, &apps.borrow(), r);
            });
            let (weak, apps) = (ui.as_weak(), installed.clone());
            ui.on_search_apps(move |_| {
                if let Some(ui) = weak.upgrade() {
                    sync_settings(&ui, a, &apps.borrow());
                }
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
            let (droid, req_first) = (android.clone(), first.clone());
            ui.on_request(move |key| {
                req_first.borrow_mut().requested(&key);
                shell::request(&droid, &key);
            });
            ui.on_take_photo(move |jamak| {
                let id = a.begin_capture(a.now());
                if let Err(e) = shell::start_capture(&android, jamak, id) {
                    log::error!("start capture failed: {e}");
                    a.cancel_capture(id);
                }
            });
            let (weak, back_first) = (ui.as_weak(), first);
            ui.on_back_pressed(move || {
                let Some(ui) = weak.upgrade() else {
                    return false;
                };
                if ui.get_screen() == Screen::Setup {
                    let mut first = back_first.borrow_mut();
                    if first.back() {
                        if let Some(p) = perms.get() {
                            sync_setup(&ui, &first, &p, a.loc());
                        }
                        return true;
                    }
                }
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
