//! No enforcement backend for this OS yet (plan tasks 12/13): the guard reports `Off`.
use super::{Enforcer, FrontApp};
use crate::dview::GuardStatus;

pub struct Unsupported;

impl Enforcer for Unsupported {
    fn start(&mut self, _on_front: Box<dyn Fn(FrontApp)>) -> GuardStatus {
        GuardStatus::Off
    }
    fn frontmost(&self) -> Option<FrontApp> {
        None
    }
    fn sweep(&self, _locked: &dyn Fn(&str) -> bool) -> usize {
        0
    }
    fn push_away(&self, _id: &str) -> bool {
        false
    }
    fn can_detect_front(&self) -> bool {
        false
    }
}
