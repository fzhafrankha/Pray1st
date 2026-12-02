//! Windows/Linux notifications through `notify-rust` (plan tasks 12/13: BELUM DIUJI).
use super::{Notice, PermState};

pub fn post(n: &Notice) {
    match notify_rust::Notification::new()
        .appname("Pray1st")
        .summary(&n.title)
        .body(&n.body)
        .show()
    {
        Ok(_) => log::info!("notify: posted {:?}", n.kind),
        Err(e) => log::warn!("notify: post failed {e}"),
    }
}

/// These systems do not ask per app.
pub fn permission(done: Box<dyn FnOnce(PermState) + Send>) {
    done(PermState::Granted);
}

pub fn request_permission(done: Box<dyn FnOnce(PermState) + Send>) {
    done(PermState::Granted);
}

/// Clicks are not reported here.
pub fn on_click(_f: fn()) {}
