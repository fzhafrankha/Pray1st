//! Slint glue (not unit-tested): the main window and the per-tick work.
use std::rc::Rc;
use std::time::Duration;

use slint::ComponentHandle;

use crate::app::App;
use crate::instance::{self, Command};

slint::include_modules!();

pub fn run(app: &'static App) -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    // Closing the main window only hides it; the process keeps running (tray, later tasks).
    window
        .window()
        .on_close_requested(|| slint::CloseRequestResponse::HideWindow);
    window.show()?;
    let weak = window.as_weak();
    let ticks = Rc::new(std::cell::Cell::new(0u32));
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(app.cfg.ui.tick_ms),
        move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                tick(app, &weak, &ticks);
            }));
            if r.is_err() {
                log::error!("tick panicked");
            }
        },
    );
    slint::run_event_loop_until_quit()
}

fn tick(app: &App, weak: &slint::Weak<AppWindow>, ticks: &std::cell::Cell<u32>) {
    let n = ticks.get().wrapping_add(1);
    ticks.set(n);
    for line in instance::take_inbox(&app.data) {
        run_command(app, weak, &line);
    }
    if n.is_multiple_of(app.cfg.ui.sysloc_every_ticks) {
        let (lang, h24) = crate::sysloc::read();
        pray1st_ui::i18n::set_device(&lang, h24);
    }
    app.refresh_if_due(app.now());
}

fn run_command(app: &App, weak: &slint::Weak<AppWindow>, line: &str) {
    match instance::parse_command(line) {
        Some(Command::Show) => {
            if let Some(w) = weak.upgrade() {
                let _ = w.show();
            }
        }
        Some(Command::Loc(lat, lon)) => {
            let now = app.now();
            let r = app.engine().set_location(lat, lon, now);
            log::info!("debug loc {lat:.2},{lon:.2} -> {:?}", r.map(|_| ()));
            app.refresh_schedules(now);
        }
        Some(Command::Jump(cmd)) => log::info!("{}", app.debug_jump(&cmd)),
        None => log::warn!("unknown command: {line}"),
    }
}
