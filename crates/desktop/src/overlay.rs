//! The lock window's show/hide state machine (plan task 4 table) and its placement per OS.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Hidden,
    Shown,
}

/// What kind of app is in front (from the enforcement backend, task 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    Own,
    Locked,
    Allowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayEvent {
    LockStarted,
    LockEnded,
    Front(Front),
    OpenRequested,
    ProofAccepted,
}

/// `can_detect_front == false` (Wayland curtain): an allowed app in front does not lower the
/// lock window, which then covers everything for the whole lock.
pub fn next_overlay(cur: Overlay, ev: OverlayEvent, can_detect_front: bool) -> Overlay {
    use Overlay::*;
    match ev {
        OverlayEvent::LockStarted | OverlayEvent::OpenRequested => Shown,
        OverlayEvent::Front(Front::Locked) => Shown,
        OverlayEvent::LockEnded | OverlayEvent::ProofAccepted => Hidden,
        OverlayEvent::Front(Front::Allowed) if can_detect_front => Hidden,
        OverlayEvent::Front(Front::Allowed) => cur,
        // Pray1st itself in front (the lock window or the main window) keeps the state.
        OverlayEvent::Front(Front::Own) => cur,
    }
}

/// Puts the shown lock window over the whole main screen, above normal windows and on every
/// Space (also next to a full-screen app), and makes it key so the first click acts.
/// `false` when the window could not be reached (it is then left where winit put it).
#[cfg(target_os = "macos")]
pub fn place_overlay(window: &slint::Window) -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSFloatingWindowLevel, NSScreen, NSView, NSWindowCollectionBehavior};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;

    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let placed = window.with_winit_window(|w| {
        let RawWindowHandle::AppKit(h) = w.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: winit's live NSView for this window; only the pointer crosses objc2 versions.
        let view: &NSView = unsafe { h.ns_view.cast::<NSView>().as_ref() };
        let win = view.window()?;
        win.setLevel(NSFloatingWindowLevel);
        win.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
        if let Some(screen) = NSScreen::mainScreen(mtm) {
            win.setFrame_display(screen.frame(), true);
        }
        win.makeKeyAndOrderFront(None);
        Some(())
    });
    placed.flatten().is_some()
}

/// Other OSes (plan tasks 12/13): the primary monitor, through winit.
#[cfg(not(target_os = "macos"))]
pub fn place_overlay(window: &slint::Window) -> bool {
    use slint::winit_030::WinitWindowAccessor;
    let placed = window.with_winit_window(|w| {
        let m = w.primary_monitor().or_else(|| w.current_monitor())?;
        w.set_outer_position(m.position());
        let _ = w.request_inner_size(m.size());
        w.set_window_level(slint::winit_030::winit::window::WindowLevel::AlwaysOnTop);
        w.focus_window();
        Some(())
    });
    placed.flatten().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_table() {
        use Overlay::*;
        use OverlayEvent::*;
        assert_eq!(next_overlay(Hidden, LockStarted, true), Shown);
        assert_eq!(next_overlay(Shown, LockStarted, true), Shown);
        assert_eq!(next_overlay(Hidden, OpenRequested, true), Shown);
        assert_eq!(
            next_overlay(Hidden, Front(super::Front::Locked), true),
            Shown
        );
        assert_eq!(
            next_overlay(Shown, Front(super::Front::Allowed), true),
            Hidden
        );
        assert_eq!(
            next_overlay(Hidden, Front(super::Front::Allowed), true),
            Hidden
        );
        assert_eq!(
            next_overlay(Shown, Front(super::Front::Allowed), false),
            Shown
        ); // Wayland: tirai
        assert_eq!(next_overlay(Shown, Front(super::Front::Own), true), Shown);
        assert_eq!(next_overlay(Hidden, Front(super::Front::Own), true), Hidden);
        assert_eq!(next_overlay(Shown, ProofAccepted, false), Hidden);
        assert_eq!(next_overlay(Shown, LockEnded, false), Hidden);
        assert_eq!(next_overlay(Hidden, LockEnded, true), Hidden);
    }
}
