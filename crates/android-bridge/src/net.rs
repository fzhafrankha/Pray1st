//! `DeferredHttp`: an `HttpGet` that never blocks its caller (the Engine runs under a mutex
//! the AccessibilityService also takes). A miss is queued for a background worker and
//! answered with `Err`, so the schedule falls back offline; once the worker has fetched a
//! batch it calls `on_batch`, which refreshes the schedules and now finds the bodies ready.
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use prayer_core::{HttpError, HttpGet};

#[derive(Default)]
struct State {
    ready: HashMap<String, String>,
    failed: HashMap<String, Instant>,
    pending: HashSet<String>,
}

#[derive(Clone)]
pub struct DeferredHttp {
    state: Arc<Mutex<State>>,
    tx: Sender<String>,
    retry_after: Duration,
}

fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl DeferredHttp {
    /// Starts the worker thread; it exits once every clone is dropped.
    pub fn spawn(
        inner: Box<dyn HttpGet>,
        retry_after: Duration,
        on_batch: Box<dyn Fn() + Send>,
    ) -> DeferredHttp {
        let (tx, rx) = mpsc::channel::<String>();
        let state: Arc<Mutex<State>> = Arc::default();
        let shared = state.clone();
        std::thread::spawn(move || {
            let mut next = rx.recv().ok();
            while let Some(url) = next {
                // No state lock across the fetch or on_batch: on_batch locks the Engine,
                // whose refresh calls `get` again.
                // A panic must not kill the worker (all later fetches would be lost).
                let r = catch_unwind(AssertUnwindSafe(|| inner.get(&url)))
                    .unwrap_or_else(|_| Err(HttpError("fetch panicked".into())));
                let mut s = lock(&shared);
                s.pending.remove(&url);
                match r {
                    Ok(body) => {
                        log::info!("fetch ok {url}");
                        s.ready.insert(url, body);
                    }
                    Err(e) => {
                        log::warn!("fetch failed {url}: {e}");
                        s.failed.insert(url, Instant::now());
                    }
                }
                drop(s);
                next = rx.try_recv().ok().or_else(|| {
                    if catch_unwind(AssertUnwindSafe(&on_batch)).is_err() {
                        log::error!("on_batch panicked");
                    }
                    rx.recv().ok()
                });
            }
        });
        DeferredHttp {
            state,
            tx,
            retry_after,
        }
    }

    /// Back online: failed URLs may be fetched again right away.
    pub fn reset_failures(&self) {
        lock(&self.state).failed.clear();
    }

    /// Drops bodies already consumed by a refresh, so a later refresh fetches fresh data.
    pub fn clear_ready(&self) {
        lock(&self.state).ready.clear();
    }
}

impl HttpGet for DeferredHttp {
    /// Never blocks: a ready body, else `Err` (queued once unless it failed recently).
    fn get(&self, url: &str) -> Result<String, HttpError> {
        let mut s = lock(&self.state);
        if let Some(body) = s.ready.get(url) {
            return Ok(body.clone());
        }
        if s.failed
            .get(url)
            .is_some_and(|t| t.elapsed() < self.retry_after)
        {
            return Err(HttpError(format!("failed recently: {url}")));
        }
        s.failed.remove(url);
        if s.pending.insert(url.to_string()) && self.tx.send(url.to_string()).is_err() {
            s.pending.remove(url);
        }
        Err(HttpError("deferred".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::{MQ_URL, MYQURAN};
    use prayer_core::model::Source;
    use prayer_core::testutil::{FakeHttp, wib};
    use prayer_core::{Config, DeviceIdentity, DeviceKind, Engine, Store};
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering::SeqCst;

    struct Counting(FakeHttp, Arc<AtomicUsize>);

    impl HttpGet for Counting {
        fn get(&self, url: &str) -> Result<String, HttpError> {
            self.1.fetch_add(1, SeqCst);
            self.0.get(url)
        }
    }

    fn deferred(
        inner: FakeHttp,
        retry: Duration,
    ) -> (DeferredHttp, mpsc::Receiver<()>, Arc<AtomicUsize>) {
        let count = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = mpsc::channel();
        let h = DeferredHttp::spawn(
            Box::new(Counting(inner, count.clone())),
            retry,
            Box::new(move || {
                let _ = tx.send(());
            }),
        );
        (h, rx, count)
    }

    #[test]
    fn first_get_defers_then_serves_body() {
        let (h, batches, _) = deferred(FakeHttp::with("u", "body"), Duration::from_secs(900));
        assert!(h.get("u").is_err());
        batches.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(h.get("u").unwrap(), "body");
    }

    #[test]
    fn failed_url_not_refetched_until_reset() {
        let (h, batches, count) = deferred(FakeHttp::empty(), Duration::from_secs(900));
        assert!(h.get("u").is_err());
        batches.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(h.get("u").is_err());
        assert_eq!(count.load(SeqCst), 1);
        h.reset_failures();
        assert!(h.get("u").is_err());
        batches.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(count.load(SeqCst), 2);
    }

    #[test]
    fn failed_url_retried_after_retry_after() {
        let (h, batches, count) = deferred(FakeHttp::empty(), Duration::ZERO);
        assert!(h.get("u").is_err());
        batches.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(h.get("u").is_err());
        batches.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(count.load(SeqCst), 2);
    }

    #[test]
    fn duplicate_gets_fetch_once() {
        let (h, batches, count) = deferred(FakeHttp::with("u", "b"), Duration::from_secs(900));
        let _ = h.get("u");
        let _ = h.get("u");
        batches.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(count.load(SeqCst), 1);
    }

    #[test]
    fn clear_ready_defers_again() {
        let (h, batches, _) = deferred(FakeHttp::with("u", "b"), Duration::from_secs(900));
        let _ = h.get("u");
        batches.recv_timeout(Duration::from_secs(5)).unwrap();
        h.clear_ready();
        assert!(h.get("u").is_err());
    }

    #[test]
    fn engine_never_waits_and_upgrades_after_fetch() {
        let (h, batches, _) = deferred(FakeHttp::with(MQ_URL, MYQURAN), Duration::from_secs(900));
        let device = DeviceIdentity {
            id: "phone".into(),
            kind: DeviceKind::Primary,
        };
        let mut e = Engine::new(
            Config::embedded(),
            Store::open_in_memory().unwrap(),
            Box::new(h.clone()),
            device,
        );
        e.set_location(-6.2088, 106.8456, wib(1, 0, 0)).unwrap();
        assert_eq!(
            e.snapshot(wib(1, 9, 0)).unwrap().today.unwrap().source,
            Source::Offline
        );
        batches.recv_timeout(Duration::from_secs(5)).unwrap();
        e.refresh_schedules(wib(1, 9, 0)).unwrap();
        assert_eq!(
            e.snapshot(wib(1, 9, 0)).unwrap().today.unwrap().source,
            Source::MyQuran
        );
    }
}
