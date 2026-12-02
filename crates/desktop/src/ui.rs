//! Slint glue (not unit-tested): the main window and the per-tick work. Decisions live in
//! `dview`; this file copies view models into Slint properties.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use pray1st_core::{LockPhase, PrayerKey, Snapshot};
use pray1st_ui::i18n::{K, Loc};
use pray1st_ui::view::{HomeState as Hs, HomeView, home_view, lock_view, snap_tz};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::app::{App, Receipt};
use crate::dview::{self, GuardStatus, RowBadge as Rb, StepState as Ss};
use crate::enforce::{self, Enforcer, FrontApp, Transition, front_kind, transition};
use crate::instance::{self, Command};
use crate::location::{self, LocSource, OsLocState, ip_due, parse_geojs, rounded};
use crate::media::MediaHold;
use crate::notify::{self, Notifier, PermState};
use crate::overlay::{Front, Overlay, OverlayEvent, next_overlay, place_overlay, set_kiosk};
use crate::prefs::Prefs;
use crate::tray::{Tray, TrayAction, tray_view};

slint::include_modules!();

/// After pushing a locked app away, an allowed app coming in front within this time was
/// activated by macOS, not by the user.
const PUSH_GRACE: Duration = Duration::from_millis(3000);

/// The windows and the state that is not in the Engine.
struct Shell {
    app: &'static App,
    main: AppWindow,
    lock: LockWindow,
    enforcer: RefCell<Box<dyn Enforcer>>,
    /// The enforcement backend's status (a debug `guard` command can override it).
    guard: Cell<GuardStatus>,
    /// The catalog language last copied into `DTr`.
    labels: Cell<Option<Loc>>,
    ticks: Cell<u32>,
    overlay: Cell<Overlay>,
    /// The prayer locked at the last tick (lock start / end detection).
    locked: Cell<Option<PrayerKey>>,
    /// The locked prayer the windows show (set by `refresh`): an "I have prayed" press proves
    /// this one only.
    shown: Cell<Option<PrayerKey>>,
    /// The last "I have prayed", for the Proof screen.
    receipt: RefCell<Option<Receipt>>,
    /// When a locked app was last pushed away (see `PUSH_GRACE`).
    pushed: Cell<Option<Instant>>,
    /// Created once the event loop runs.
    tray: RefCell<Option<Tray>>,
    notifier: RefCell<Notifier>,
    media: RefCell<MediaHold>,
    /// The OS location permission as last reported.
    os_loc: Cell<OsLocState>,
    started: Instant,
    /// When the IP estimate was last requested.
    last_ip: Cell<Option<Instant>>,
    /// The Location screen was opened by the app (no region), not by the location chip.
    auto_location: Cell<bool>,
    /// The notification permission as last reported.
    notif: Cell<PermState>,
    /// Installed apps for the App rules screen: read once per visit on a background thread.
    installed: RefCell<Option<Vec<(String, String)>>>,
    apps_loading: Cell<bool>,
    rules_query: RefCell<String>,
    /// The last refused change on Settings / App rules / Uzur ("" when none).
    message: RefCell<String>,
}

pub fn run(app: &'static App) -> Result<(), slint::PlatformError> {
    let shell = Rc::new(Shell {
        app,
        main: AppWindow::new()?,
        lock: LockWindow::new()?,
        enforcer: RefCell::new(enforce::backend()),
        guard: Cell::new(GuardStatus::Off),
        labels: Cell::new(None),
        ticks: Cell::new(0),
        overlay: Cell::new(Overlay::Hidden),
        locked: Cell::new(None),
        shown: Cell::new(None),
        receipt: RefCell::new(None),
        pushed: Cell::new(None),
        tray: RefCell::new(None),
        notifier: RefCell::new(Notifier::default()),
        media: RefCell::new(MediaHold::default()),
        os_loc: Cell::new(OsLocState::Unknown),
        started: Instant::now(),
        last_ip: Cell::new(None),
        auto_location: Cell::new(false),
        notif: Cell::new(PermState::Unknown),
        installed: RefCell::new(None),
        apps_loading: Cell::new(false),
        rules_query: RefCell::new(String::new()),
        message: RefCell::new(String::new()),
    });
    // Closing the main window only hides it; the process keeps running (tray, later tasks).
    shell
        .main
        .window()
        .on_close_requested(|| slint::CloseRequestResponse::HideWindow);
    // The lock window cannot be closed while a lock is on.
    let s = shell.clone();
    shell.lock.window().on_close_requested(move || {
        let locked = s
            .app
            .engine()
            .snapshot(s.app.now())
            .map_or(true, |snap| matches!(snap.phase, LockPhase::Locked { .. }));
        if locked {
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            s.overlay.set(Overlay::Hidden);
            set_kiosk(false);
            slint::CloseRequestResponse::HideWindow
        }
    });
    wire(&shell);
    start_guard(&shell);
    // Welcome, then Setup, until each was finished once (frames 01, 02).
    let prefs = Prefs::load(&prefs_path(app));
    if !prefs.welcomed {
        shell.main.set_screen(Screen::Welcome);
    } else if !prefs.setup_done {
        shell.main.set_screen(Screen::Setup);
    }
    SHELL.with(|w| *w.borrow_mut() = Rc::downgrade(&shell));
    start_notifications();
    start_location(&shell);
    refresh(&shell);
    shell.main.show()?;
    let s = shell.clone();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(app.cfg.ui.tick_ms),
        move || guarded("tick", || tick(&s)),
    );
    let s = shell.clone();
    slint::Timer::single_shot(Duration::ZERO, move || guarded("tray", || start_tray(&s)));
    slint::run_event_loop_until_quit()
}

/// Starts watching the front app ("Restart the guard" calls it again).
fn start_guard(shell: &Rc<Shell>) {
    let weak = Rc::downgrade(shell);
    let guard = shell.enforcer.borrow_mut().start(Box::new(move |app| {
        if let Some(s) = weak.upgrade() {
            guarded("front", || on_front(&s, app));
        }
    }));
    log::info!("enforce: guard {guard:?}");
    shell.guard.set(guard);
}

/// Opens a System Settings pane (or any URL) with `open`.
fn open_url(url: &str) {
    if url.is_empty() {
        return;
    }
    if let Err(e) = std::process::Command::new("open").arg(url).spawn() {
        log::warn!("open {url} failed: {e}");
    }
}

fn perms(shell: &Shell) -> dview::Perms {
    dview::Perms {
        location: shell.os_loc.get(),
        notifications: shell.notif.get(),
        guard: shell.guard.get(),
        autostart: crate::autostart::enabled(),
        installed: std::env::current_exe().is_ok_and(|e| crate::autostart::is_installed_exe(&e)),
    }
}

/// The start-at-login button: on, or off outside a lock (fail-closed on a store error).
fn toggle_autostart(shell: &Shell) {
    use crate::autostart;
    let app = shell.app;
    if autostart::enabled() {
        let allowed = app
            .engine()
            .snapshot(app.now())
            .map_err(|_| pray1st_core::SettingsError::Locked)
            .and_then(|s| autostart::may_disable(&s.phase));
        if let Err(e) = allowed {
            log::info!("autostart off refused: {e}");
            return;
        }
        log::info!("autostart off -> {:?}", autostart::disable());
    } else {
        let exe = match std::env::current_exe() {
            Ok(e) if autostart::is_installed_exe(&e) => e,
            _ => return log::info!("autostart refused: not an installed app"),
        };
        log::info!(
            "autostart on {} -> {:?}",
            exe.display(),
            autostart::enable(&exe)
        );
    }
    let path = prefs_path(app);
    let mut p = Prefs::load(&path);
    p.autostart = autostart::enabled();
    if let Err(e) = p.save(&path) {
        log::warn!("prefs not saved: {e}");
    }
    refresh(shell);
}

fn setup_action(shell: &Rc<Shell>, key: &str) {
    log::info!("setup {key}");
    match key {
        "location" if shell.os_loc.get() == OsLocState::Unknown => location::request(),
        "location" => open_url(location::settings_url()),
        "notifications" if shell.notif.get() == PermState::Unknown => {
            notify::request_permission(Box::new(|st| {
                log::info!("notify: {}", perm_word(st));
                note_notif(st);
            }))
        }
        "notifications" => open_url(notify::settings_url()),
        "guard" => start_guard(shell),
        "autostart" => toggle_autostart(shell),
        _ => {}
    }
    refresh(shell);
}

fn wire_setup(shell: &Rc<Shell>) {
    let d = shell.main.global::<SetupData>();
    let s = shell.clone();
    d.on_action(move |key| guarded("setup", || setup_action(&s, &key)));
    let s = shell.clone();
    d.on_start(move || {
        guarded("welcome", || {
            log::info!("welcome: start setting up");
            let path = prefs_path(s.app);
            let mut p = Prefs::load(&path);
            p.welcomed = true;
            if let Err(e) = p.save(&path) {
                log::warn!("prefs not saved: {e}");
            }
            go(&s, Screen::Setup);
        })
    });
    let s = shell.clone();
    d.on_finish(move || {
        guarded("setup-done", || {
            log::info!("setup: done");
            let path = prefs_path(s.app);
            let mut p = Prefs::load(&path);
            p.setup_done = true;
            if let Err(e) = p.save(&path) {
                log::warn!("prefs not saved: {e}");
            }
            go(&s, Screen::Home);
        })
    });
}

fn set_setup(shell: &Shell, loc: Loc) {
    let d = shell.main.global::<SetupData>();
    let p = perms(shell);
    let ui = |r: dview::SetupRow| SetupRowUi {
        key: r.key.into(),
        title: r.title.into(),
        body: r.body.into(),
        done: r.done,
        button: r.button.unwrap_or_default().into(),
    };
    let mut rows: Vec<SetupRowUi> = dview::setup_rows(&p, loc).into_iter().map(ui).collect();
    if let Some(login) = rows.pop() {
        d.set_login(login);
    }
    set_model(|| d.get_rows(), |m| d.set_rows(m), rows);
    d.set_all_done(dview::all_done(&p));
    let lead = shell.app.core_cfg.lock.default_lead_minutes;
    let points = [
        (K::WelcomePoint1, loc.t(K::WelcomePoint1Body).to_string()),
        (K::WelcomePoint2, loc.f(K::WelcomePoint2Body, &[&lead])),
        (K::WelcomePoint3, loc.t(K::DWelcome3Body).to_string()),
    ]
    .into_iter()
    .map(|(k, body)| {
        let (number, title) = dview::welcome_point(k, loc);
        PointUi {
            number: number.into(),
            title: title.into(),
            body: body.into(),
        }
    })
    .collect();
    set_model(|| d.get_points(), |m| d.set_points(m), points);
}

thread_local! {
    /// The shell, for tray menu events (they arrive through `invoke_from_event_loop`).
    static SHELL: RefCell<std::rc::Weak<Shell>> = const { RefCell::new(std::rc::Weak::new()) };
}

/// The tray icon and its menu; menu clicks come back to the main thread.
fn start_tray(shell: &Rc<Shell>) {
    match Tray::new() {
        Ok(t) => *shell.tray.borrow_mut() = Some(t),
        Err(e) => return log::error!("tray failed: {e}"),
    }
    tray_icon::menu::MenuEvent::set_event_handler(Some(std::sync::Arc::new(
        |e: tray_icon::menu::MenuEvent| {
            let Some(action) = Tray::action(&e.id) else {
                return;
            };
            // Called by muda from an OS callback: no panic may unwind out of it.
            let post = std::panic::catch_unwind(move || {
                slint::invoke_from_event_loop(move || {
                    if let Some(s) = SHELL.with(|w| w.borrow().upgrade()) {
                        guarded("tray-menu", || tray_action(&s, action));
                    }
                })
            });
            match post {
                Ok(Ok(())) => {}
                Ok(Err(e)) => log::error!("tray menu event lost: {e}"),
                Err(_) => log::error!("tray menu handler panicked"),
            }
        },
    )));
    refresh(shell);
}

fn prefs_path(app: &App) -> std::path::PathBuf {
    app.data.join("prefs.toml")
}

/// A stored manual area first, then the OS location (asks once when undecided).
fn start_location(shell: &Rc<Shell>) {
    let app = shell.app;
    if let Some(id) = Prefs::load(&prefs_path(app)).manual_kabkota {
        apply_manual(app, &id);
    }
    location::start(
        Box::new(move |(lat, lon)| {
            if let Err(e) = app.set_location(lat, lon, LocSource::Os, app.now()) {
                log::warn!("location: os rejected: {e}");
            }
        }),
        Box::new({
            let weak = Rc::downgrade(shell);
            move |st| {
                log::info!("location: permission {st:?}");
                if let Some(s) = weak.upgrade() {
                    s.os_loc.set(st);
                }
                if st == OsLocState::Unknown {
                    location::request();
                }
            }
        }),
    );
}

/// Sets the stored/chosen kab/kota as the location (its centroid).
fn apply_manual(app: &App, id: &str) -> bool {
    let Some(k) = pray1st_core::kabkota_by_id(id) else {
        log::warn!("location: unknown kabkota {id}");
        return false;
    };
    match app.set_location(k.lat, k.lon, LocSource::Manual, app.now()) {
        Ok(_) if app.loc_source() == Some(LocSource::Manual) => {
            log::info!("location: manual {id}");
            true
        }
        // The OS location of this session wins; the choice is kept for when it is gone.
        Ok(_) => {
            log::info!("location: manual {id} kept for later (os wins)");
            false
        }
        Err(e) => {
            log::warn!("location: manual rejected: {e}");
            false
        }
    }
}

fn wire_location(shell: &Rc<Shell>) {
    let d = shell.main.global::<LocData>();
    d.on_allow(|| {
        guarded("loc-allow", || {
            location::request();
            // Denied before: only System Settings can change it.
            if let Some(s) = SHELL.with(|w| w.borrow().upgrade())
                && s.os_loc.get() == OsLocState::Denied
            {
                open_url(location::settings_url());
            }
        })
    });
    let s = shell.clone();
    d.on_search(move |q| {
        guarded("loc-search", || {
            let rows: Vec<LocRow> =
                pray1st_core::kabkota_search(&q, s.app.cfg.location.search_limit)
                    .into_iter()
                    .map(|k| LocRow {
                        id: k.id.into(),
                        name: pray1st_ui::view::title_case(&k.lokasi).into(),
                    })
                    .collect();
            s.main
                .global::<LocData>()
                .set_results(ModelRc::new(VecModel::from(rows)));
        })
    });
    let s = shell.clone();
    d.on_pick(move |id| {
        guarded("loc-pick", || {
            let app = s.app;
            if pray1st_core::kabkota_by_id(&id).is_none() {
                return;
            }
            apply_manual(app, &id);
            let path = prefs_path(app);
            let mut p = Prefs::load(&path);
            p.manual_kabkota = Some(id.to_string());
            if let Err(e) = p.save(&path) {
                log::warn!("prefs not saved: {e}");
            }
            app.refresh_schedules(app.now());
            let d = s.main.global::<LocData>();
            d.set_results(ModelRc::default());
            go(&s, Screen::Home);
        })
    });
}

/// The IP estimate in the background when no OS fix and no manual choice (never under the
/// Engine mutex; only a GET).
fn ip_if_due(shell: &Shell) {
    let app = shell.app;
    let src = app.loc_source();
    let cfg = &app.cfg.location;
    // Denied or unavailable: no need to wait for the OS.
    let since_start = match shell.os_loc.get() {
        OsLocState::Denied | OsLocState::Unavailable => {
            chrono::Duration::seconds(cfg.os_timeout_secs)
        }
        _ => chrono::Duration::from_std(shell.started.elapsed()).unwrap_or_default(),
    };
    let last = shell
        .last_ip
        .get()
        .map(|t| chrono::Duration::from_std(t.elapsed()).unwrap_or_default());
    let due = ip_due(
        src == Some(LocSource::Os),
        src == Some(LocSource::Manual),
        since_start,
        last,
        cfg,
    );
    if !due {
        return;
    }
    shell.last_ip.set(Some(Instant::now()));
    let url = cfg.ip_url.clone();
    let timeout = app.core_cfg.schedule.http_timeout_secs;
    let spawned = std::thread::Builder::new()
        .name("ip-location".into())
        .spawn(move || {
            use pray1st_core::HttpGet;
            let run = std::panic::AssertUnwindSafe(|| {
                match pray1st_core::UreqHttp::new(timeout)
                    .get(&url)
                    .map(|b| parse_geojs(&b))
                {
                    Ok(Some(f)) => {
                        if let Err(e) = app.set_location(f.0, f.1, LocSource::Ip, app.now()) {
                            log::warn!("location: ip rejected {}: {e}", rounded(f));
                        }
                    }
                    Ok(None) => log::warn!("location: ip answer unreadable"),
                    Err(e) => log::info!("location: ip failed: {e}"),
                }
            });
            if std::panic::catch_unwind(run).is_err() {
                log::error!("location: ip panicked");
            }
        });
    if let Err(e) = spawned {
        log::error!("location: no thread: {e}");
    }
}

/// Notification clicks open Pray1st; asks for permission once (the dialog comes from the
/// bundle) and logs the answer.
fn start_notifications() {
    notify::on_click(|| {
        if let Some(s) = SHELL.with(|w| w.borrow().upgrade()) {
            log::info!("notify: clicked");
            guarded("notify-click", || open_app(&s));
        }
    });
    notify::permission(Box::new(|st| match st {
        PermState::Unknown => notify::request_permission(Box::new(|st| {
            log::info!("notify: {}", perm_word(st));
            note_notif(st);
        })),
        st => {
            log::info!("notify: {}", perm_word(st));
            note_notif(st);
        }
    }));
}

/// Stores a permission answer (it arrives on some thread) on the main thread.
fn note_notif(st: PermState) {
    let post = slint::invoke_from_event_loop(move || {
        if let Some(s) = SHELL.with(|w| w.borrow().upgrade()) {
            s.notif.set(st);
        }
    });
    if let Err(e) = post {
        log::warn!("notify: state lost: {e}");
    }
}

/// Asks the OS for the current notification permission again (it may change in System
/// Settings while Pray1st runs).
fn recheck_notif() {
    notify::permission(Box::new(note_notif));
}

fn perm_word(st: PermState) -> &'static str {
    match st {
        PermState::Unknown => "unknown",
        PermState::Granted => "granted",
        PermState::Denied => "denied",
    }
}

/// "Open Pray1st" (tray, notification): the lock window during a lock, else the main window.
fn open_app(shell: &Shell) {
    if is_locked(shell) {
        overlay_event(shell, OverlayEvent::OpenRequested);
    } else {
        show_main(shell);
    }
}

/// A failed snapshot counts as locked (fail-closed).
fn is_locked(shell: &Shell) -> bool {
    let app = shell.app;
    app.engine()
        .snapshot(app.now())
        .map_or(true, |s| matches!(s.phase, LockPhase::Locked { .. }))
}

fn tray_action(shell: &Shell, action: TrayAction) {
    let locked = is_locked(shell);
    log::info!("tray {action:?}");
    match action {
        TrayAction::Open => open_app(shell),
        TrayAction::Prayed => prayed(shell, false),
        // "Quit" is greyed out during a lock; checked again here.
        TrayAction::Quit if locked => log::info!("quit refused: locked"),
        TrayAction::Quit => {
            crate::autostart::mark_quit(&shell.app.data);
            if let Err(e) = slint::quit_event_loop() {
                log::error!("quit failed: {e}");
            }
        }
    }
}

/// Runs a UI callback; a panic is logged instead of unwinding into Slint.
fn guarded(what: &str, f: impl FnOnce()) {
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err() {
        log::error!("{what} panicked");
    }
}

fn wire(shell: &Rc<Shell>) {
    let w = &shell.main;
    let s = shell.clone();
    w.on_navigate(move |screen| guarded("navigate", || go(&s, screen)));
    let s = shell.clone();
    w.on_chip_clicked(move || {
        guarded("chip", || {
            s.auto_location.set(false);
            go(&s, Screen::Location);
        })
    });
    wire_location(shell);
    wire_settings(shell);
    wire_setup(shell);
    let desk = w.global::<Desk>();
    let s = shell.clone();
    desk.on_manage_rules(move || guarded("manage-rules", || go(&s, Screen::Rules)));
    let s = shell.clone();
    desk.on_open_lock(move || {
        guarded("open-lock", || {
            overlay_event(&s, OverlayEvent::OpenRequested)
        })
    });
    let s = shell.clone();
    desk.on_prayed(move || guarded("prayed", || prayed(&s, false)));
    let s = shell.clone();
    desk.on_restart_guard(move || guarded("restart-guard", || setup_action(&s, "guard")));
    let s = shell.clone();
    desk.on_login_steps(move || {
        guarded("login-steps", || {
            if crate::autostart::enabled() {
                go(&s, Screen::Setup);
            } else {
                setup_action(&s, "autostart");
            }
        })
    });
    let proof = w.global::<ProofData>();
    let s = shell.clone();
    proof.on_home(move || guarded("proof-home", || go(&s, Screen::Home)));
    let s = shell.clone();
    proof.on_history(move || guarded("proof-history", || go(&s, Screen::History)));
    let s = shell.clone();
    shell
        .lock
        .on_prayed(move |jamak| guarded("lock-prayed", || prayed(&s, jamak)));
    let s = shell.clone();
    shell
        .lock
        .on_open_app(move |id| guarded("open-app", || open_allowed(&s, &id)));
}

fn go(shell: &Shell, screen: Screen) {
    shell.message.borrow_mut().clear();
    if screen != Screen::Rules {
        *shell.installed.borrow_mut() = None;
        shell.rules_query.borrow_mut().clear();
    } else if shell.installed.borrow().is_none() {
        load_apps(shell);
    }
    if matches!(screen, Screen::Settings | Screen::Setup) {
        recheck_notif();
    }
    shell.main.set_screen(screen);
    refresh(shell);
}

/// Reads the installed apps on a background thread (a few hundred `Info.plist` files).
fn load_apps(shell: &Shell) {
    if shell.apps_loading.replace(true) {
        return;
    }
    let spawned = std::thread::Builder::new().name("apps".into()).spawn(|| {
        let apps = std::panic::catch_unwind(crate::apps::installed).unwrap_or_else(|_| {
            log::error!("apps: listing panicked");
            Vec::new()
        });
        log::info!("apps: {} installed", apps.len());
        let post = slint::invoke_from_event_loop(move || {
            if let Some(s) = SHELL.with(|w| w.borrow().upgrade()) {
                s.apps_loading.set(false);
                if s.main.get_screen() == Screen::Rules {
                    *s.installed.borrow_mut() = Some(apps);
                    refresh(&s);
                }
            }
        });
        if let Err(e) = post {
            log::error!("apps: list lost: {e}");
        }
    });
    if let Err(e) = spawned {
        shell.apps_loading.set(false);
        log::error!("apps: no thread: {e}");
    }
}

/// Shows a refused change (`SettingsLocked`, …) on the screen and in the log.
fn settings_result(shell: &Shell, what: &str, r: Result<(), pray1st_core::SettingsError>) {
    let msg = match r {
        Ok(()) => String::new(),
        Err(e) => {
            log::info!("{what} refused: {e}");
            shell
                .app
                .loc()
                .t(pray1st_ui::settings_view::settings_message(&e))
                .to_string()
        }
    };
    *shell.message.borrow_mut() = msg;
    refresh(shell);
}

fn wire_settings(shell: &Rc<Shell>) {
    let d = shell.main.global::<SetData>();
    let s = shell.clone();
    d.on_step(move |i, delta| {
        guarded("lead", || {
            let app = s.app;
            let r = app.change_lead(i.max(0) as usize, delta, app.now());
            log::info!("lead {i} {delta:+} -> {:?}", app.lead_minutes());
            settings_result(&s, "lead", r);
        })
    });
    let s = shell.clone();
    d.on_choose_language(move |i| {
        guarded("language", || {
            let Some((l, _)) = pray1st_ui::settings_view::LANGUAGES.get(i.max(0) as usize) else {
                return;
            };
            let r = s.app.set_language(*l, s.app.now());
            log::info!("language {l:?}");
            settings_result(&s, "language", r);
        })
    });
    let s = shell.clone();
    d.on_rules(move || guarded("rules", || go(&s, Screen::Rules)));
    let s = shell.clone();
    d.on_uzur(move || guarded("uzur", || go(&s, Screen::Uzur)));
    let s = shell.clone();
    d.on_perms(move || guarded("perms", || go(&s, Screen::Setup)));
    let r = shell.main.global::<RulesData>();
    let s = shell.clone();
    r.on_toggle(move |id, on| {
        guarded("rule", || {
            let app = s.app;
            // Switch on = locked at prayer time.
            let res = app.engine().set_app_allowed(&id, !on, app.now());
            log::info!("rule {id} locked={on} -> {:?}", res.as_ref().map(|_| ()));
            settings_result(&s, "rule", res);
        })
    });
    let s = shell.clone();
    r.on_search(move |q| {
        guarded("rule-search", || {
            *s.rules_query.borrow_mut() = q.to_string();
            refresh(&s);
        })
    });
    let s = shell.clone();
    shell.main.global::<UzurData>().on_set(move |on| {
        guarded("uzur-set", || {
            let r = s.app.set_uzur(on, s.app.now());
            log::info!("uzur {on} -> {:?}", r.as_ref().map(|_| ()));
            settings_result(&s, "uzur", r);
        })
    });
}

/// "I have prayed" (lock window, Home): records, lowers the lock window and opens "Proof
/// accepted"; a refusal is shown on the lock window.
fn prayed(shell: &Shell, jamak: bool) {
    let app = shell.app;
    let Some(shown) = shell.shown.get() else {
        return log::info!("proof button: no lock shown");
    };
    match app.press_done(shown, jamak, app.now()) {
        Ok(r) => {
            *shell.receipt.borrow_mut() = Some(r);
            shell.lock.set_error("".into());
            shell.lock.set_jamak(false);
            overlay_event(shell, OverlayEvent::ProofAccepted);
            shell.main.set_screen(Screen::Proof);
            refresh(shell);
            show_main(shell);
        }
        Err(k) => {
            log::info!("proof button refused: {}", Loc::ID.t(k));
            shell.lock.set_error(app.loc().t(k).into());
            overlay_event(shell, OverlayEvent::OpenRequested);
        }
    }
}

/// The main window in front (an occluded window is not redrawn).
fn show_main(shell: &Shell) {
    if let Err(e) = shell.main.show() {
        return log::error!("main window show failed: {e}");
    }
    activate_app();
    shell.main.window().request_redraw();
}

/// An app came in front (or launched): a locked one is pushed away and the lock window shown;
/// an allowed one in front lowers the lock window.
fn on_front(shell: &Shell, app: FrontApp) {
    let now = shell.app.now();
    let kind = front_kind(&app, enforce::OWN_ID, shell.app.is_locked_app(&app.id, now));
    let in_front = {
        let e = shell.enforcer.borrow();
        if kind == Front::Locked {
            e.push_away(&app.id);
            shell.pushed.set(Some(Instant::now()));
        }
        e.frontmost().is_some_and(|f| f.id == app.id)
    };
    // macOS activates the next app (or leaves a full-screen Space) right after a hide; that
    // app was not the user's choice, so the lock window is brought back instead of lowered.
    let after_push = shell.pushed.get().is_some_and(|t| t.elapsed() < PUSH_GRACE);
    if kind == Front::Allowed && in_front && after_push && shell.overlay.get() == Overlay::Shown {
        log::info!("overlay kept: {} came in front after a hide", app.id);
        return show_lock(shell);
    }
    // An allowed app launched in the background does not lower the lock window.
    if kind == Front::Locked || in_front {
        if kind == Front::Allowed && shell.overlay.get() == Overlay::Shown {
            log::info!("front: {} allowed", app.id);
        }
        overlay_event(shell, OverlayEvent::Front(kind));
    }
}

/// Applies `ev` to the overlay state and shows or hides the lock window.
fn overlay_event(shell: &Shell, ev: OverlayEvent) {
    let before = shell.overlay.get();
    let after = next_overlay(before, ev, shell.enforcer.borrow().can_detect_front());
    shell.overlay.set(after);
    if before == after && !(after == Overlay::Shown && ev == OverlayEvent::OpenRequested) {
        return;
    }
    log::info!("overlay {after:?} on {ev:?}");
    match after {
        Overlay::Shown => show_lock(shell),
        Overlay::Hidden => {
            set_kiosk(false);
            let _ = shell.lock.hide();
        }
    }
}

/// The lock window over the whole main screen, in front, on every Space.
fn show_lock(shell: &Shell) {
    refresh(shell);
    set_openable(shell);
    if let Err(e) = shell.lock.show() {
        return log::error!("lock window show failed: {e}");
    }
    activate_app();
    if !place_overlay(shell.lock.window()) {
        log::warn!("lock window: not placed");
    }
    set_kiosk(true);
}

/// "Tetap bisa dibuka" on the lock window: the installed `openable` apps (plan task 5b).
fn set_openable(shell: &Shell) {
    let app = shell.app;
    let installed = crate::apps::installed_of(&app.cfg.apps.current().openable);
    let (line, buttons) = dview::openable(&installed, app.loc());
    shell.lock.set_openable_line(line.into());
    let rows: Vec<OpenableApp> = buttons
        .into_iter()
        .map(|(id, name, a11y)| OpenableApp {
            id: id.into(),
            name: name.into(),
            a11y: a11y.into(),
        })
        .collect();
    shell
        .lock
        .set_openable(slint::ModelRc::new(slint::VecModel::from(rows)));
}

/// An "Open …" button on the lock window: the app comes in front (the Dock is hidden and app
/// switching blocked); its activation then lowers the lock window like any allowed app.
fn open_allowed(shell: &Shell, id: &str) {
    let allowed = shell
        .app
        .cfg
        .apps
        .current()
        .openable
        .iter()
        .any(|a| a == id);
    if !allowed {
        return log::warn!("open refused: {id} is not openable");
    }
    // Chosen by the user, so not mistaken for macOS activating the next app after a hide.
    shell.pushed.set(None);
    log::info!("open {id} -> {}", crate::apps::open(id));
}

/// Brings Pray1st (an agent app without a Dock icon) in front of the active app.
#[cfg(target_os = "macos")]
fn activate_app() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    match MainThreadMarker::new() {
        // Deprecated on macOS 14 in favour of `activate`, which does not exist on 13.
        #[allow(deprecated)]
        Some(mtm) => NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true),
        None => log::warn!("activate: not on the main thread"),
    }
}

#[cfg(not(target_os = "macos"))]
fn activate_app() {}

fn tick(shell: &Shell) {
    let app = shell.app;
    let n = shell.ticks.get().wrapping_add(1);
    shell.ticks.set(n);
    for line in instance::take_inbox(&app.data) {
        run_command(shell, &line);
    }
    if n.is_multiple_of(app.cfg.ui.sysloc_every_ticks) {
        let (lang, h24) = crate::sysloc::read();
        pray1st_ui::i18n::set_device(&lang, h24);
    }
    app.refresh_if_due(app.now());
    ip_if_due(shell);
    if n.is_multiple_of(5) && matches!(shell.main.get_screen(), Screen::Setup | Screen::Settings) {
        recheck_notif();
    }
    let now = app.now();
    let snap = match app.engine().snapshot(now) {
        Ok(s) => s,
        Err(e) => return log::error!("snapshot failed: {e}"),
    };
    let notices =
        shell
            .notifier
            .borrow_mut()
            .tick(&snap, now, shell.guard.get(), &app.cfg.notify, app.loc());
    for n in notices {
        log::info!("notify: {:?}", n.kind);
        notify::post(n);
    }
    let media = shell
        .media
        .borrow_mut()
        .tick(&snap.phase, now, &app.cfg.media);
    crate::media::run(media);
    let phase = snap.phase;
    let key = match phase {
        LockPhase::Locked { key, .. } => Some(key),
        LockPhase::Free => None,
    };
    match transition(shell.locked.replace(key), &phase) {
        Transition::Started(_) => {
            let now = app.now();
            // Fail-closed: a store error hides the app (always-allowed apps never fail).
            let locked = |id: &str| app.is_locked_app(id, now).unwrap_or(true);
            let n = shell.enforcer.borrow().sweep(&locked);
            log::info!("enforce: sweep {n}");
            if n > 0 {
                shell.pushed.set(Some(Instant::now()));
            }
            shell.lock.set_jamak(false);
            shell.lock.set_error("".into());
            overlay_event(shell, OverlayEvent::LockStarted);
        }
        Transition::Ended => overlay_event(shell, OverlayEvent::LockEnded),
        Transition::None => {}
    }
    // Safety net for a missed notification: a locked app in front is pushed away again.
    if key.is_some() {
        let front = shell.enforcer.borrow().frontmost();
        if let Some(f) = front {
            let kind = front_kind(&f, enforce::OWN_ID, app.is_locked_app(&f.id, app.now()));
            if kind == Front::Locked {
                on_front(shell, f);
            }
        }
    }
    refresh(shell);
}

fn run_command(shell: &Shell, line: &str) {
    let app = shell.app;
    match instance::parse_command(line) {
        Some(Command::Show) => {
            if shell.overlay.get() == Overlay::Shown {
                show_lock(shell);
            } else {
                show_main(shell);
            }
        }
        Some(Command::Loc(lat, lon)) => {
            let now = app.now();
            // As if the OS reported it (wins over manual and IP).
            let r = app.set_location(lat, lon, LocSource::Os, now);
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
            shell.main.set_color_scheme(s.clone().into());
            shell.lock.set_color_scheme(s.into());
        }
        Some(Command::Allow(id)) => {
            let r = app.engine().set_app_allowed(&id, true, app.now());
            log::info!("debug allow {id} -> {:?}", r.map_err(|e| e.to_string()));
        }
        Some(Command::Screen(name)) => {
            let screen = match name.as_str() {
                "history" => Screen::History,
                "settings" => Screen::Settings,
                "rules" => Screen::Rules,
                "uzur" => Screen::Uzur,
                "welcome" => Screen::Welcome,
                "setup" => Screen::Setup,
                "location" => Screen::Location,
                _ => Screen::Home,
            };
            log::info!("debug screen {name}");
            go(shell, screen);
            show_main(shell);
        }
        Some(Command::Quit) => tray_action(shell, TrayAction::Quit),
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
fn refresh(shell: &Shell) {
    let (w, app) = (&shell.main, shell.app);
    let now = app.now();
    let loc = app.loc();
    if shell.labels.get() != Some(loc) {
        set_labels(&w.global::<DTr>(), loc);
        set_labels(&shell.lock.global::<DTr>(), loc);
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
        (Screen::Home, Hs::NoLocation) => {
            shell.auto_location.set(true);
            Screen::Location
        }
        (Screen::Location, Hs::Loading | Hs::Ready) if shell.auto_location.get() => Screen::Home,
        (s, _) => s,
    };
    w.set_screen(screen);
    let (title, sub) = dview::header(to_screen(screen), &snap.phase, now, h.offline, guard, loc);
    w.set_page_title(title.into());
    w.set_page_subtitle(sub.into());
    w.set_date_line(h.date_line.clone().into());
    let src = app.loc_source();
    let (place, time) = dview::location_chip(&snap, now, src == Some(LocSource::Ip), loc);
    let note = match src {
        Some(LocSource::Ip) => loc.t(K::DIpApprox).to_string(),
        Some(LocSource::Manual) => loc.f(K::DManualActive, &[&h.place]),
        _ => String::new(),
    };
    let ld = w.global::<LocData>();
    ld.set_note(note.into());
    let (title, sub) = match snap.region {
        Some(_) => (place.clone(), time.clone()),
        None => (
            loc.t(K::WaitingLocation).to_string(),
            loc.t(K::AllowLocation).to_string(),
        ),
    };
    ld.set_title(title.into());
    ld.set_sub(sub.into());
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
    if let Some(t) = shell.tray.borrow_mut().as_mut() {
        t.update(
            &tray_view(&snap, now, app.lead_minutes(), app.uzur(), loc),
            loc,
        );
    }
    set_lock(shell, &snap, now, loc);
    match screen {
        Screen::History => set_history(shell, now, loc),
        Screen::Welcome | Screen::Setup => set_setup(shell, loc),
        Screen::Settings | Screen::Rules | Screen::Uzur => set_settings(shell, &snap, &h, loc),
        _ => {}
    }
    if let Some(r) = *shell.receipt.borrow() {
        set_proof(w, &r, &snap, &h, now, loc);
    }
}

fn set_lock(shell: &Shell, snap: &Snapshot, now: DateTime<Utc>, loc: Loc) {
    let (w, l) = (&shell.main, &shell.lock);
    shell.shown.set(match snap.phase {
        LockPhase::Locked { key, .. } => Some(key),
        LockPhase::Free => None,
    });
    let Some(d) = dview::desk_lock(snap, now, loc) else {
        return;
    };
    l.set_date_line(w.get_date_line());
    let (title, sub) = dview::header(
        dview::Screen::Home,
        &snap.phase,
        now,
        false,
        shell.guard.get(),
        loc,
    );
    l.set_page_title(title.into());
    l.set_page_subtitle(sub.into());
    l.set_chip_place(w.get_chip_place());
    l.set_chip_time(w.get_chip_time());
    l.set_lock_title(d.view.title.into());
    l.set_sub(d.sub.into());
    l.set_countdown_s(
        d.view
            .until_start_s
            .map_or(-1, |s| s.min(i32::MAX as i64) as i32),
    );
    l.set_countdown_label(loc.t(K::NotifUntilPrayer).into());
    l.set_big_text(loc.t(K::PrayerTimeIn).into());
    l.set_body_title(d.body_title.into());
    l.set_body(d.body.into());
    l.set_progress(d.progress.map_or(-1, |p| p as i32));
    l.set_progress_start(d.progress_start.into());
    l.set_progress_end(d.progress_end.into());
    l.set_window_end(d.view.window_end.into());
    l.set_jamak_label(d.view.jamak_label.unwrap_or_default().into());
    l.set_jamak_note(d.view.jamak_note.into());
    l.set_proof_enabled(d.view.proof_enabled);
    l.set_caption(d.caption.into());
}

fn set_history(shell: &Shell, now: DateTime<Utc>, loc: Loc) {
    use pray1st_ui::history::CellKind;
    let app = shell.app;
    let days = pray1st_ui::history::load_history(
        &mut app.engine(),
        now,
        app.cfg.ui.history_days,
        &app.data.join("journal"),
        loc,
    )
    .unwrap_or_else(|e| {
        log::warn!("history failed: {e}");
        Vec::new()
    });
    let d = shell.main.global::<HistData>();
    d.set_range(loc.f(K::HistoryRange, &[&app.cfg.ui.history_days]).into());
    let summary = days
        .first()
        .map(|t| dview::today_summary(t, loc))
        .unwrap_or_default()
        .into_iter()
        .map(|(n, label)| SumRow {
            count: n.to_string().into(),
            label: label.into(),
        })
        .collect();
    set_model(|| d.get_summary(), |m| d.set_summary(m), summary);
    let ui_days: Vec<HistDay> = days
        .iter()
        .enumerate()
        .map(|(i, day)| {
            // Today highlights its latest recorded prayer (frame 10).
            let latest = (i == 0)
                .then(|| {
                    day.cells
                        .iter()
                        .rposition(|c| !matches!(c.kind, CellKind::NotYet | CellKind::Before))
                })
                .flatten();
            let cells: Vec<HistCell> = day
                .cells
                .iter()
                .enumerate()
                .map(|(j, c)| HistCell {
                    prayer: c.prayer.clone().into(),
                    detail: c.detail.clone().into(),
                    status: c.status.into(),
                    tone: match c.kind {
                        CellKind::OnTime | CellKind::Jamak => 0,
                        CellKind::Missed => 2,
                        _ => 1,
                    },
                    current: Some(j) == latest,
                    label: c.label.clone().into(),
                })
                .collect();
            HistDay {
                date: day.date.clone().into(),
                today: i == 0,
                cells: ModelRc::new(VecModel::from(cells)),
            }
        })
        .collect();
    // Nested models compare by identity: rebuild only when the text changed.
    let key: Vec<String> = days.iter().map(|d| format!("{d:?}")).collect();
    let changed = HIST_KEY.with(|k| {
        let same = *k.borrow() == key;
        *k.borrow_mut() = key;
        !same
    });
    if changed || d.get_days().row_count() != ui_days.len() {
        d.set_days(ModelRc::new(VecModel::from(ui_days)));
    }
}

thread_local! {
    /// What the History models were built from (see `set_history`).
    static HIST_KEY: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn set_settings(shell: &Shell, snap: &Snapshot, h: &HomeView, loc: Loc) {
    use pray1st_ui::settings_view::{AppState, LANGUAGES, app_rows, filter_rows, lead_rows};
    let app = shell.app;
    let locked = matches!(snap.phase, LockPhase::Locked { .. });
    let d = shell.main.global::<SetData>();
    d.set_locked(locked);
    d.set_message(shell.message.borrow().clone().into());
    d.set_lead_help(
        loc.f(K::LeadHelp, &[&app.core_cfg.lock.max_lead_minutes])
            .into(),
    );
    let leads = lead_rows(&app.engine(), loc)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, value)| LeadRow {
            name: name.into(),
            value: value.into(),
        })
        .collect();
    set_model(|| d.get_leads(), |m| d.set_leads(m), leads);
    let langs = LANGUAGES.iter().map(|(_, k)| loc.t(*k).into()).collect();
    set_model(|| d.get_languages(), |m| d.set_languages(m), langs);
    let lang = app.language();
    d.set_language(LANGUAGES.iter().position(|(l, _)| *l == lang).unwrap_or(0) as i32);
    let ok = dview::all_done(&perms(shell));
    d.set_perms_ok(ok);
    d.set_perms_title(
        if ok {
            format!("✓ {}", loc.t(K::PermsAllOn))
        } else {
            loc.t(K::PermsIncomplete).to_string()
        }
        .into(),
    );

    let r = shell.main.global::<RulesData>();
    let installed = shell.installed.borrow();
    r.set_loading(installed.is_none());
    let rows = installed
        .as_deref()
        .map(|i| app_rows(&app.engine(), i, crate::enforce::OWN_ID, loc))
        .transpose()
        .unwrap_or_else(|e| {
            log::warn!("rules failed: {e}");
            None
        })
        .unwrap_or_default();
    let (pl, pf) = dview::policy_lines(&rows, loc);
    r.set_policy_locked(pl.into());
    r.set_policy_free(pf.into());
    let rows = filter_rows(rows, &shell.rules_query.borrow())
        .into_iter()
        .map(|row| RuleRow {
            id: row.pkg.into(),
            label: row.label.into(),
            note: row.note.into(),
            on: row.state.locked(),
            fixed: match row.state {
                AppState::AlwaysAllowed => loc.t(K::FixedAllowed).into(),
                AppState::NeverAllowed => loc.t(K::FixedLocked).into(),
                _ => "".into(),
            },
        })
        .collect();
    set_model(|| r.get_rows(), |m| r.set_rows(m), rows);

    let u = shell.main.global::<UzurData>();
    let on = app.uzur();
    u.set_on(on);
    u.set_can_toggle(on || !locked);
    u.set_place(h.place.clone().into());
    let times = h
        .rows
        .iter()
        .map(|r| TimeRow {
            name: r.name.clone().into(),
            time: r.time.clone().into(),
            current: r.next,
        })
        .collect();
    set_model(|| u.get_times(), |m| u.set_times(m), times);
}

fn set_proof(
    w: &AppWindow,
    r: &Receipt,
    snap: &Snapshot,
    h: &HomeView,
    now: DateTime<Utc>,
    loc: Loc,
) {
    let p = w.global::<ProofData>();
    let (v, lines) = dview::desk_proof(r, snap, now, loc);
    p.set_overline(v.overline.into());
    p.set_when(v.when.into());
    p.set_statuses(v.statuses.into());
    // The card's big line fits a clock only: "besok"/"tomorrow" joins the name line.
    let name = if h.next_day.is_empty() {
        h.next_name.clone()
    } else {
        format!("{} · {}", h.next_name, h.next_day)
    };
    p.set_next_name(name.into());
    p.set_next_time(h.next_clock.clone().into());
    p.set_next_lock(v.next_lock.into());
    let partner = match r.key.prayer {
        pray1st_core::Prayer::Dzuhur => Some(pray1st_core::Prayer::Ashar),
        pray1st_core::Prayer::Maghrib => Some(pray1st_core::Prayer::Isya),
        _ => None,
    };
    let note = partner
        .filter(|_| r.jamak)
        .map(|q| loc.f(K::JamakNote, &[&loc.prayer(q)]))
        .unwrap_or_default();
    p.set_jamak_note(note.into());
    let lines: Vec<slint::SharedString> = lines.into_iter().map(Into::into).collect();
    set_model(|| p.get_lines(), |m| p.set_lines(m), lines);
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

/// Static labels in the chosen language (each window has its own `DTr`).
fn set_labels(t: &DTr<'_>, loc: Loc) {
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
    t.set_loc_button(s(K::LocButton));
    t.set_manual_or(s(K::DManualOr));
    t.set_city_search(s(K::DCitySearch));
    t.set_location_footnote(s(K::LocationFootnote));
    t.set_privacy_title(s(K::LocationPrivacyTitle));
    t.set_privacy_body(s(K::DLocPrivacyBody));
    t.set_privacy_note(s(K::DLocPrivacyNote));
    t.set_after_title(s(K::DAfterLocTitle));
    t.set_after_1(s(K::DAfterLoc1));
    t.set_after_2(s(K::DAfterLoc2));
    t.set_after_3(s(K::DAfterLoc3));
    t.set_after_note(s(K::DAfterLocNote));
    t.set_loading(s(K::LoadingSchedule));
    t.set_lock_overline(up(K::LockOverline));
    t.set_proof_card(s(K::DProofCard));
    t.set_proof_card_body(s(K::DProofCardBody));
    t.set_reachable_body(s(K::ReachableBody));
    t.set_settings_locked(s(K::SettingsLocked));
    t.set_recorded_title(s(K::RecordedTitle));
    t.set_proof_accepted(s(K::ProofAccepted));
    t.set_proof_home(s(K::ProofHome));
    t.set_proof_history(s(K::ProofHistory));
    t.set_proof_unlocked(s(K::DProofUnlocked));
    t.set_return_title(s(K::DReturnTitle));
    t.set_return_body(s(K::DReturnBody));
    t.set_welcome_overline(up(K::WelcomeOverline));
    t.set_welcome_hero(s(K::WelcomeHero));
    t.set_welcome_body(s(K::WelcomeBody));
    t.set_welcome_start(s(K::WelcomeStart));
    t.set_welcome_footnote(s(K::DWelcomeFootnote));
    t.set_private_title(s(K::DPrivateTitle));
    t.set_private_body(s(K::DPrivateBody));
    t.set_done(s(K::Done));
    t.set_setup_overline(up(K::DSetupOverline));
    t.set_setup_header(s(K::DSetupHeader));
    t.set_disclosure_headline(s(K::DisclosureHeadline));
    t.set_disclosure_body(s(K::DDisclosureBody));
    t.set_disclosure_no_read(s(K::DDisclosureNoRead));
    t.set_keep_quiet_title(s(K::ExtraTitle));
    t.set_setup_done(s(K::DSetupDone));
    t.set_setup_todo(s(K::DSetupTodo));
    t.set_setup_footer(s(K::DSetupFooter));
    t.set_open_schedule(s(K::ExtraDone));
    // Only macOS hides apps without Accessibility or Screen Recording.
    t.set_no_special_perm(if cfg!(target_os = "macos") {
        s(K::DNoSpecialPerm)
    } else {
        "".into()
    });
    t.set_col_recorded(up(K::DColRecorded));
    t.set_range_title(s(K::DRangeTitle));
    t.set_history_local(s(K::HistoryLocal));
    t.set_summary_title(s(K::DSummaryTitle));
    t.set_journal_title(s(K::DJournalTitle));
    t.set_journal_body(s(K::DJournalBody));
    t.set_journal_note(s(K::DJournalNote));
    t.set_no_history(s(K::NoHistory));
    t.set_history_empty(s(K::HistoryEmptyBody));
    t.set_lead_header(s(K::LeadHeader));
    t.set_outside_lock(s(K::DOutsideLock));
    t.set_language_header(s(K::LanguageHeader));
    t.set_app_rules(s(K::AppRules));
    t.set_app_rules_help(s(K::AppRulesHelp));
    t.set_manage_apps(s(K::DManageApps));
    t.set_uzur_mode(s(K::UzurMode));
    t.set_uzur_help(s(K::UzurHelp));
    t.set_open_uzur(s(K::DOpenUzur));
    t.set_perms_manage(s(K::DPermsManage));
    t.set_manage_perms(s(K::DManagePerms));
    t.set_rules_headline(s(K::DRulesHeadline));
    t.set_rules_free(s(K::DRulesFree));
    t.set_search_apps(s(K::SearchApps));
    t.set_no_app_match(s(K::NoAppMatch));
    t.set_rules_saved(s(K::DRulesSaved));
    t.set_system_title(s(K::SystemTitle));
    t.set_system_body(s(K::DSystemBody));
    t.set_system_reach(s(K::DSystemReach));
    t.set_policy_title(s(K::DPolicyTitle));
    t.set_policy_settings(s(K::DPolicySettings));
    t.set_policy_outside(s(K::DPolicyOutside));
    t.set_on(s(K::DOn));
    t.set_off(s(K::DOff));
    t.set_uzur_on_overline(up(K::UzurOnOverline));
    t.set_uzur_off_overline(up(K::DUzurOffOverline));
    t.set_uzur_on_title(s(K::UzurOnTitle));
    t.set_uzur_on_body(s(K::UzurOnBody));
    t.set_uzur_off(s(K::UzurOff));
    t.set_uzur_on(s(K::DUzurOn));
    t.set_uzur_changes_title(s(K::UzurChangesTitle));
    t.set_uzur_change_1(s(K::UzurChange1));
    t.set_uzur_change_2(s(K::UzurChange2));
    t.set_uzur_change_3(s(K::UzurChange3));
    t.set_schedule_runs(s(K::DScheduleRuns));
    t.set_before_title(s(K::DBeforeTitle));
    t.set_uzur_changes_note(s(K::UzurChangesNote));
    t.set_uzur_off_note(s(K::UzurOffNote));
}
