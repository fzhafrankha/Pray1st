//! Windows (GlobalSystemMediaTransportControls) and Linux (MPRIS) come with plan tasks 12/13.
pub fn pause_all() -> usize {
    log::info!("media: pause unavailable");
    0
}
