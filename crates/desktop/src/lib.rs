//! Pray1st desktop: one user process (no admin rights) with the schedule window, the lock
//! window and (later tasks) tray, notifications and enforcement. Decisions live in host-tested
//! modules; `ui.rs` is Slint glue.
pub mod app;
pub mod apps;
pub mod autostart;
pub mod config;
pub mod dview;
pub mod enforce;
pub mod instance;
pub mod location;
pub mod logger;
pub mod media;
pub mod notify;
pub mod overlay;
pub mod paths;
pub mod prefs;
pub mod sysloc;
#[cfg(test)]
mod testsupport;
pub mod tray;
mod ui;

use std::sync::OnceLock;
use std::time::Duration;

use pray1st_core::{Config, UreqHttp};
use pray1st_ui::net::DeferredHttp;

use crate::app::App;
use crate::config::DesktopConfig;
use crate::instance::SecondAction;

static APP: OnceLock<App> = OnceLock::new();

pub fn run() {
    let data = paths::data_dir();
    if let Err(e) = std::fs::create_dir_all(&data) {
        eprintln!("pray1st: cannot create {}: {e}", data.display());
        return;
    }
    logger::init(&data);
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Held (never dropped) for the life of the process: the single-instance lock.
    let _lock = match instance::try_lock(&data) {
        Ok(Ok(f)) => {
            // A "Quit" before this start is history now.
            autostart::take_quit_marker(&data);
            f
        }
        Ok(Err(f)) => match instance::second_instance_action(&args) {
            SecondAction::Wait => {
                log::info!("autostart waits for the main instance");
                if let Err(e) = f.lock() {
                    log::error!("instance lock failed: {e}");
                    return;
                }
                // The user chose "Quit": stay quit until the next login (exit 0 is not
                // restarted by launchd).
                if autostart::take_quit_marker(&data) {
                    log::info!("autostart: main instance was quit, not taking over");
                    return;
                }
                f
            }
            SecondAction::Forward(line) => {
                match instance::push_inbox(&data, &line) {
                    Ok(()) => log::info!("forwarded to the main instance: {line}"),
                    Err(e) => log::error!("inbox write failed: {e}"),
                }
                return;
            }
        },
        Err(e) => {
            log::error!("instance lock failed: {e}");
            return;
        }
    };
    log::info!("pray1st-desktop start data={}", data.display());
    #[cfg(target_os = "macos")]
    keep_timers_on_time();
    let (lang, h24) = sysloc::read();
    pray1st_ui::i18n::set_device(&lang, h24);

    let cfg = DesktopConfig::embedded();
    let http = DeferredHttp::spawn(
        Box::new(UreqHttp::new(Config::embedded().schedule.http_timeout_secs)),
        Duration::from_secs(cfg.schedule.retry_failed_after_mins as u64 * 60),
        Box::new(|| {
            if let Some(a) = APP.get() {
                a.refresh_schedules(a.now());
            }
        }),
    );
    let now = chrono::Utc::now();
    let app = match App::new(&data, cfg, Box::new(http), now) {
        Ok(a) => APP.get_or_init(|| a),
        Err(e) => {
            log::error!("store open failed: {e}");
            return;
        }
    };
    if let Err(e) = ui::run(app) {
        log::error!("ui failed: {e}");
    }
    log::info!("pray1st-desktop exit");
}

/// macOS App Nap throttles the timers of an occluded app (a forwarded command waited 17 s);
/// the lock must start and end on time. Idle system sleep stays allowed.
#[cfg(target_os = "macos")]
fn keep_timers_on_time() {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
    let token = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
        &NSString::from_str("Prayer lock timing"),
    );
    // Held for the life of the process.
    std::mem::forget(token);
}
