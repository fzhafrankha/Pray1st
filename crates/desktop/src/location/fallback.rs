//! No OS location here yet (plan tasks 12/13): manual choice and the IP estimate only.
use super::{Fix, OsLocState};

pub fn start(_on_fix: Box<dyn Fn(Fix)>, on_state: Box<dyn Fn(OsLocState)>) {
    on_state(OsLocState::Unavailable);
}

pub fn request() {}

pub fn settings_url() -> &'static str {
    ""
}
