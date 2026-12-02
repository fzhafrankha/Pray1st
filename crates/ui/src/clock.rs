//! Bridge clock: real UTC plus a debug offset, so debug builds can jump to lock/proof/end.
use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{DateTime, Duration, Utc};
use pray1st_core::{LockPhase, Snapshot};

#[derive(Debug, Default)]
pub struct Clock {
    offset_ms: AtomicI64,
}

impl Clock {
    pub fn new() -> Clock {
        Clock::default()
    }

    fn offset(&self) -> Duration {
        Duration::milliseconds(self.offset_ms.load(Ordering::Relaxed))
    }

    pub fn now(&self) -> DateTime<Utc> {
        Utc::now() + self.offset()
    }

    /// `false` (clock unchanged) when the new offset would put `now()` out of range.
    pub fn shift(&self, by: Duration) -> bool {
        self.offset_ms
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |ms| {
                let new = ms.checked_add(by.num_milliseconds())?;
                Utc::now().checked_add_signed(Duration::try_milliseconds(new)?)?;
                Some(new)
            })
            .is_ok()
    }

    pub fn reset(&self) {
        self.offset_ms.store(0, Ordering::Relaxed);
    }

    /// Bridge time -> device wall time (for alarms and chronometers).
    pub fn to_real(&self, t: DateTime<Utc>) -> DateTime<Utc> {
        t - self.offset()
    }
}

#[derive(Debug, PartialEq)]
pub enum DebugJump {
    By(Duration),
    Reset,
}

/// Debug hook: how far to shift the clock for `cmd` (`lock`, `prelock`, `proof`, `end`,
/// `reset`, `+N`/`-N` seconds). `None` for an unknown command or a target the snapshot lacks.
pub fn debug_target(
    snap: &Snapshot,
    now: DateTime<Utc>,
    cmd: &str,
    margin: Duration,
) -> Option<DebugJump> {
    let until_lock = || snap.countdown.as_ref()?.until_lock;
    let by = match cmd {
        "reset" => return Some(DebugJump::Reset),
        "lock" => until_lock()? + margin,
        "prelock" => until_lock()? - margin,
        "proof" => match &snap.phase {
            LockPhase::Locked { prayer_start, .. } => *prayer_start + margin - now,
            LockPhase::Free => snap.countdown.as_ref()?.prayer_at + margin - now,
        },
        "end" => match &snap.phase {
            LockPhase::Locked { end, .. } => *end + margin - now,
            LockPhase::Free => return None,
        },
        _ if cmd.starts_with(['+', '-']) => Duration::try_seconds(cmd.parse().ok()?)?,
        _ => return None,
    };
    Some(DebugJump::By(by))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::phone_engine;
    use pray1st_core::testutil::wib;

    #[test]
    fn to_real_undoes_shift() {
        let c = Clock::new();
        c.shift(chrono::Duration::minutes(10));
        let t = wib(1, 12, 0);
        assert_eq!(c.to_real(t), wib(1, 11, 50));
    }

    #[test]
    fn out_of_range_shift_is_rejected() {
        let c = Clock::new();
        assert!(!c.shift(chrono::Duration::days(365 * 300_000)));
        assert!(!c.shift(chrono::Duration::MAX));
        assert_eq!(c.to_real(wib(1, 12, 0)), wib(1, 12, 0)); // offset untouched
        let _ = c.now(); // still usable
        let s = phone_engine().snapshot(wib(1, 11, 50)).unwrap();
        let m = chrono::Duration::seconds(30);
        assert_eq!(
            debug_target(&s, wib(1, 11, 50), "+9223372036854775807", m),
            None
        );
    }

    #[test]
    fn debug_targets_from_snapshot() {
        let mut e = phone_engine();
        let m = chrono::Duration::seconds(30);
        let mut by = |t, cmd| match debug_target(&e.snapshot(t).unwrap(), t, cmd, m) {
            Some(DebugJump::By(d)) => d.num_seconds(),
            other => panic!("{other:?}"),
        };
        assert_eq!(by(wib(1, 11, 21), "lock"), 14 * 60 + 30);
        assert_eq!(by(wib(1, 11, 21), "prelock"), 13 * 60 + 30);
        assert_eq!(by(wib(1, 11, 40), "proof"), 5 * 60 + 30);
        assert_eq!(by(wib(1, 11, 50), "end"), 3 * 3600 + 20 * 60 + 30);
        assert_eq!(by(wib(1, 11, 50), "+90"), 90);
        assert_eq!(by(wib(1, 11, 50), "-90"), -90);
        let s = e.snapshot(wib(1, 11, 50)).unwrap();
        assert_eq!(
            debug_target(&s, wib(1, 11, 50), "reset", m),
            Some(DebugJump::Reset)
        );
        assert_eq!(debug_target(&s, wib(1, 11, 50), "bogus", m), None);
        let s = e.snapshot(wib(1, 11, 40)).unwrap(); // terkunci, Dzuhur belum masuk
        assert_eq!(debug_target(&s, wib(1, 11, 40), "lock", m), None);
    }
}
