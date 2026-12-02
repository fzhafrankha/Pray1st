//! Slint glue (not unit-tested): the main window and the per-tick work. Decisions live in
//! `dview`; this file copies view models into Slint properties.
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use pray1st_core::{LockPhase, Snapshot};
use pray1st_ui::i18n::{K, Loc};
use pray1st_ui::view::{HomeState as Hs, HomeView, home_view, lock_view, snap_tz};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::app::App;
use crate::dview::{self, GuardStatus, RowBadge as Rb, StepState as Ss};
use crate::instance::{self, Command};

slint::include_modules!();

/// State of the window that is not in the Engine.
struct Shell {
    app: &'static App,
    /// The enforcement backend's status (plan task 5); `Active` until then.
    guard: Cell<GuardStatus>,
    /// The catalog language last copied into `DTr`.
    labels: Cell<Option<Loc>>,
    ticks: Cell<u32>,
}

pub fn run(app: &'static App) -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    // Closing the main window only hides it; the process keeps running (tray, later tasks).
    window
        .window()
        .on_close_requested(|| slint::CloseRequestResponse::HideWindow);
    let shell = Rc::new(Shell {
        app,
        guard: Cell::new(GuardStatus::Active),
        labels: Cell::new(None),
        ticks: Cell::new(0),
    });
    wire(&window, &shell);
    refresh(&window, &shell);
    window.show()?;
    let weak = window.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(app.cfg.ui.tick_ms),
        move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if let Some(w) = weak.upgrade() {
                    tick(&w, &shell);
                }
            }));
            if r.is_err() {
                log::error!("tick panicked");
            }
        },
    );
    slint::run_event_loop_until_quit()
}

/// Runs a UI callback; a panic is logged instead of unwinding into Slint.
fn guarded(what: &str, f: impl FnOnce()) {
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err() {
        log::error!("{what} panicked");
    }
}

fn wire(w: &AppWindow, shell: &Rc<Shell>) {
    let (weak, s) = (w.as_weak(), shell.clone());
    w.on_navigate(move |screen| {
        guarded("navigate", || {
            if let Some(w) = weak.upgrade() {
                w.set_screen(screen);
                refresh(&w, &s);
            }
        })
    });
    let desk = w.global::<Desk>();
    let (weak, s) = (w.as_weak(), shell.clone());
    desk.on_manage_rules(move || {
        guarded("manage-rules", || {
            if let Some(w) = weak.upgrade() {
                w.set_screen(Screen::Rules);
                refresh(&w, &s);
            }
        })
    });
    // Wired by plan task 4 (lock window), 5 (guard) and 10 (start at login).
    desk.on_open_lock(|| log::info!("open lock requested"));
    desk.on_prayed(|| log::info!("prayed requested"));
    desk.on_restart_guard(|| log::info!("restart guard requested"));
    desk.on_login_steps(|| log::info!("start at login requested"));
}

fn tick(w: &AppWindow, shell: &Shell) {
    let app = shell.app;
    let n = shell.ticks.get().wrapping_add(1);
    shell.ticks.set(n);
    for line in instance::take_inbox(&app.data) {
        run_command(w, shell, &line);
    }
    if n.is_multiple_of(app.cfg.ui.sysloc_every_ticks) {
        let (lang, h24) = crate::sysloc::read();
        pray1st_ui::i18n::set_device(&lang, h24);
    }
    app.refresh_if_due(app.now());
    refresh(w, shell);
}

fn run_command(w: &AppWindow, shell: &Shell, line: &str) {
    let app = shell.app;
    match instance::parse_command(line) {
        Some(Command::Show) => {
            let _ = w.show();
        }
        Some(Command::Loc(lat, lon)) => {
            let now = app.now();
            let r = app.engine().set_location(lat, lon, now);
            log::info!("debug loc {lat:.2},{lon:.2} -> {:?}", r.map(|_| ()));
            app.refresh_schedules(now);
        }
        Some(Command::Jump(cmd)) => log::info!("{}", app.debug_jump(&cmd)),
        Some(Command::Guard(g)) => {
            log::info!("debug guard {g:?}");
            shell.guard.set(g);
        }
        Some(Command::Lang(l)) => {
            log::info!("debug lang {l:?} -> {:?}", app.set_language(l, app.now()));
        }
        Some(Command::Scheme(s)) => {
            log::info!("debug scheme {s}");
            w.set_color_scheme(s.into());
        }
        None => log::warn!("unknown command: {line}"),
    }
}

fn to_screen(s: Screen) -> dview::Screen {
    match s {
        Screen::Welcome => dview::Screen::Welcome,
        Screen::Setup => dview::Screen::Setup,
        Screen::Location => dview::Screen::Location,
        Screen::Home => dview::Screen::Home,
        Screen::History => dview::Screen::History,
        Screen::Settings => dview::Screen::Settings,
        Screen::Rules => dview::Screen::Rules,
        Screen::Uzur => dview::Screen::Uzur,
        Screen::Proof => dview::Screen::Proof,
    }
}

/// Replaces a model only when its rows changed (most ticks change nothing).
fn set_model<T: Clone + PartialEq + 'static>(
    get: impl Fn() -> ModelRc<T>,
    set: impl Fn(ModelRc<T>),
    rows: Vec<T>,
) {
    if !get().iter().eq(rows.iter().cloned()) {
        set(ModelRc::new(VecModel::from(rows)));
    }
}

/// Keeps the last screen when the snapshot fails.
fn refresh(w: &AppWindow, shell: &Shell) {
    let app = shell.app;
    let now = app.now();
    let loc = app.loc();
    if shell.labels.get() != Some(loc) {
        set_labels(w, loc);
        shell.labels.set(Some(loc));
    }
    let snap = match app.engine().snapshot(now) {
        Ok(s) => s,
        Err(e) => return log::error!("snapshot failed: {e}"),
    };
    let records = match &snap.today {
        Some(d) => app.engine().store().records_between(d.date, d.date),
        None => Ok(Vec::new()),
    }
    .unwrap_or_else(|e| {
        log::warn!("today's records failed: {e}");
        Vec::new()
    });
    let soon = chrono::Duration::minutes(app.cfg.ui.lock_soon_mins);
    let h = home_view(&snap, now, app.uzur(), soon, &records, loc);
    let guard = shell.guard.get();

    // Home without a region is the Location screen, and back once there is one.
    let screen = match (w.get_screen(), h.state) {
        (Screen::Home, Hs::NoLocation) => Screen::Location,
        (Screen::Location, Hs::Loading | Hs::Ready) => Screen::Home,
        (s, _) => s,
    };
    w.set_screen(screen);
    let (title, sub) = dview::header(to_screen(screen), &snap.phase, now, h.offline, guard, loc);
    w.set_page_title(title.into());
    w.set_page_subtitle(sub.into());
    w.set_date_line(h.date_line.clone().into());
    let (place, time) = dview::location_chip(&snap, now, false, loc);
    w.set_chip_place(place.into());
    w.set_chip_time(time.into());
    let side = dview::side_guard(guard, snap.today.is_some(), loc);
    w.set_guard_visible(side.is_some());
    if let Some(g) = side {
        w.set_guard_title(g.title.into());
        w.set_guard_body(g.body.into());
        w.set_guard_footnote(g.footnote.into());
    }
    set_home(w, &snap, &h, now, guard, loc);
}

fn set_home(
    w: &AppWindow,
    snap: &Snapshot,
    h: &HomeView,
    now: DateTime<Utc>,
    guard: GuardStatus,
    loc: Loc,
) {
    let d = w.global::<Desk>();
    let locked = matches!(snap.phase, LockPhase::Locked { .. });
    d.set_mode(match (locked, guard, h.state) {
        (true, _, _) => HomeMode::Locked,
        (_, GuardStatus::Off, _) => HomeMode::GuardOff,
        (_, _, Hs::Ready) => HomeMode::Free,
        _ => HomeMode::Loading,
    });
    d.set_offline(h.offline);
    d.set_place(h.place.clone().into());
    d.set_place_overline(h.place.to_uppercase().into());
    d.set_source(h.source.clone().into());
    d.set_sunrise_line(h.sunrise_line.clone().into());
    let zone = now.with_timezone(&snap_tz(snap)).format("%Z").to_string();
    d.set_all_times_in(loc.f(K::DAllTimesIn, &[&zone]).into());
    let rows = dview::desk_rows(h, &snap.phase, loc)
        .into_iter()
        .map(|r| DeskRowUi {
            name: r.name.into(),
            time: r.time.into(),
            status: r.status.into(),
            badge: match r.badge {
                Rb::Done => RowBadge::Done,
                Rb::Active => RowBadge::Active,
                Rb::Next => RowBadge::Next,
                Rb::Scheduled => RowBadge::Scheduled,
                Rb::Plain => RowBadge::Plain,
            },
        })
        .collect();
    set_model(|| d.get_rows(), |m| d.set_rows(m), rows);
    d.set_next_name(h.next_name.clone().into());
    d.set_next_time(h.next_time.clone().into());
    d.set_countdown_s(h.countdown_s.map_or(-1, |s| s.min(i32::MAX as i64) as i32));
    d.set_lock_line(h.lock_line.clone().into());

    let r = dview::reminder(snap, now, loc).unwrap_or_default();
    d.set_rem_name(r.name.into());
    d.set_rem_prayer_at(r.prayer_at.into());
    d.set_rem_countdown_s(r.countdown_s.map_or(-1, |s| s.min(i32::MAX as i64) as i32));
    d.set_rem_countdown_label(r.countdown_label.into());
    d.set_rem_line(r.line.into());
    d.set_rem_progress(r.progress as i32);
    d.set_rem_progress_start(r.progress_start.into());
    d.set_rem_progress_end(r.progress_end.into());
    d.set_rem_window_end(r.window_end.into());
    let steps = dview::prep_steps(snap, now, loc)
        .map(|st| {
            st.into_iter()
                .map(|(title, body, state)| StepUi {
                    title: title.into(),
                    body: body.into(),
                    state: match state {
                        Ss::Done => StepState::Done,
                        Ss::Current => StepState::Current,
                        Ss::Todo => StepState::Todo,
                    },
                })
                .collect()
        })
        .unwrap_or_default();
    set_model(|| d.get_steps(), |m| d.set_steps(m), steps);
    let lv = lock_view(snap, now, loc);
    let open = lv.as_ref().is_some_and(|l| l.proof_enabled);
    d.set_prayed_enabled(open);
    d.set_prayed_caption(
        match (&lv, open) {
            (Some(_), true) => loc.t(K::DPrayedCaption).to_string(),
            (Some(l), false) => l.proof_opens_at.clone(),
            (None, _) => String::new(),
        }
        .into(),
    );
}

/// Static labels in the chosen language.
fn set_labels(w: &AppWindow, loc: Loc) {
    let t = w.global::<DTr>();
    let s = |k: K| -> slint::SharedString { loc.t(k).into() };
    let up = |k: K| -> slint::SharedString { loc.t(k).to_uppercase().into() };
    t.set_app_name(s(K::AppName));
    t.set_tagline(s(K::DTagline));
    t.set_menu(up(K::DMenu));
    t.set_home(s(K::HomeTab));
    t.set_history(s(K::HistoryTitle));
    t.set_settings(s(K::Settings));
    t.set_footer(s(K::DFooter));
    t.set_reminder_overline(up(K::DReminderOverline));
    t.set_lock_on(s(K::NotifLockOn));
    t.set_open_reminder(s(K::NotifOpenReminder));
    t.set_prep_title(s(K::DPrepTitle));
    t.set_prep_body(s(K::DPrepBody));
    t.set_prayed(s(K::DPrayed));
    t.set_schedule_title(s(K::ScheduleTitle));
    t.set_col_prayer(up(K::DColPrayer));
    t.set_col_time(up(K::DColTime));
    t.set_col_status(up(K::DColStatus));
    t.set_focus_title(s(K::DFocusTitle));
    t.set_focus_body(s(K::DFocusBody));
    t.set_reachable_title(s(K::ReachableTitle));
    t.set_reachable_short(s(K::DReachableShort));
    t.set_whatsapp(s(K::DChipWhatsApp));
    t.set_chip_phone(s(K::DChipPhone));
    t.set_chip_contacts(s(K::DChipContacts));
    t.set_manage_rules(s(K::DManageRules));
    t.set_offline_saved(s(K::DOfflineSaved));
    t.set_offline_title(s(K::OfflineTitle));
    t.set_offline_body(s(K::OfflineBody));
    t.set_next_overline(up(K::NextOverline));
    t.set_guard_on(s(K::GuardOn));
    t.set_guard_card_body(s(K::DGuardCardBody));
    t.set_stay_title(s(K::DStayTitle));
    t.set_stay_body(s(K::DStayBody));
    t.set_stay_note(s(K::DStayNote));
    t.set_guard_off_title(s(K::GuardOffTitle));
    t.set_guard_off_body(s(K::DGuardOffBody));
    t.set_guard_off_note(s(K::DGuardOffNote));
    t.set_guard_restart(s(K::DGuardRestart));
    t.set_perms_incomplete(s(K::PermsIncomplete));
    t.set_guard_needed(s(K::DGuardNeeded));
    t.set_guard_off_schedule(s(K::GuardOffSchedule));
    t.set_keep_running(s(K::KeepRunningTitle));
    t.set_check_guard(s(K::DCheckGuard));
    t.set_check_guard_body(s(K::DCheckGuardBody));
    t.set_login_step(s(K::DLoginStep));
    t.set_login_step_body(s(K::DLoginStepBody));
    t.set_login_button(s(K::DLoginButton));
    t.set_until_prayer(s(K::NotifUntilPrayer));
    t.set_waiting_location(s(K::WaitingLocation));
    t.set_allow_location(s(K::AllowLocation));
    t.set_location_hint(s(K::LocationHint));
    t.set_loading(s(K::LoadingSchedule));
}
