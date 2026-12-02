//! The lock window's show/hide state machine (plan task 4 table). Placement per OS: task 5.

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
