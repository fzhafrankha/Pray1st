//! `DeferredHttp`: an `HttpGet` that never blocks its caller (the Engine runs under a mutex
//! the AccessibilityService also takes). A miss is queued for a background worker and
//! answered with `Err`, so the schedule falls back offline; once the worker has fetched it
//! calls `on_batch`, which refreshes the schedules and now finds the body ready.
//!
//! Only one URL is in flight at a time: each refresh asks for the next URL it needs, so a
//! fallback source (Aladhan) is only queued after the preferred one (myquran) has failed.
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pray1st_core::{HttpError, HttpGet};

#[derive(Default)]
struct State {
    ready: HashMap<String, String>,
    /// Last fetch (ok or failed): not fetched again before `retry_after`, so a response that
    /// leaves the month incomplete cannot make every refresh refetch it in a loop.
    fetched: HashMap<String, Instant>,
    pending: Option<String>,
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
    /// Starts the `prayer-net` worker thread; it exits once every clone is dropped.
    pub fn spawn(
        inner: Box<dyn HttpGet>,
        retry_after: Duration,
        on_batch: Box<dyn Fn() + Send>,
    ) -> DeferredHttp {
        let (tx, rx) = mpsc::channel::<String>();
        let state: Arc<Mutex<State>> = Arc::default();
        let shared = state.clone();
        let worker = move || {
            let mut next = rx.recv().ok();
            while let Some(url) = next {
                // No state lock across the fetch or on_batch: on_batch locks the Engine,
                // whose refresh calls `get` again.
                // A panic must not kill the worker (all later fetches would be lost).
                let r = catch_unwind(AssertUnwindSafe(|| inner.get(&url)))
                    .unwrap_or_else(|_| Err(HttpError("fetch panicked".into())));
                let mut s = lock(&shared);
                s.pending = None;
                s.fetched.insert(url.clone(), Instant::now());
                match r {
                    Ok(body) => {
                        log::info!("fetch ok {url}");
                        s.ready.insert(url, body);
                    }
                    Err(e) => log::warn!("fetch failed {url}: {e}"),
                }
                drop(s);
                next = rx.try_recv().ok().or_else(|| {
                    if catch_unwind(AssertUnwindSafe(&on_batch)).is_err() {
                        log::error!("on_batch panicked");
                    }
                    rx.recv().ok()
                });
            }
        };
        if let Err(e) = std::thread::Builder::new()
            .name("prayer-net".into())
            .spawn(worker)
        {
            // Every `get` then fails at `send`: schedules stay offline, nothing blocks.
            log::error!("prayer-net thread not started: {e}");
        }
        DeferredHttp {
            state,
            tx,
            retry_after,
        }
    }

    /// Back online: every URL may be fetched again right away.
    pub fn reset_failures(&self) {
        lock(&self.state).fetched.clear();
    }

    /// Drops bodies already consumed by a refresh.
    pub fn clear_ready(&self) {
        lock(&self.state).ready.clear();
    }
}

impl HttpGet for DeferredHttp {
    /// Never blocks: a ready body, else `Err`. Queues `url` only when it was not fetched
    /// within `retry_after` and no other URL is in flight.
    fn get(&self, url: &str) -> Result<String, HttpError> {
        let mut s = lock(&self.state);
        if let Some(body) = s.ready.get(url) {
            return Ok(body.clone());
        }
        if s.fetched
            .get(url)
            .is_some_and(|t| t.elapsed() < self.retry_after)
        {
            return Err(HttpError(format!("fetched recently: {url}")));
        }
        if s.pending.is_none() && self.tx.send(url.to_string()).is_ok() {
            s.pending = Some(url.to_string());
        }
        Err(HttpError("deferred".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testsupport::{ALADHAN_MAKKAH, MQ_URL, MYQURAN};
    use pray1st_core::model::Source;
    use pray1st_core::testutil::{FakeHttp, wib};
    use pray1st_core::{Config, DeviceIdentity, DeviceKind, Engine, Store};
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering::SeqCst;

    /// Counts and records every URL the worker really fetches.
    struct Counting(FakeHttp, Arc<AtomicUsize>, Arc<Mutex<Vec<String>>>);

    impl HttpGet for Counting {
        fn get(&self, url: &str) -> Result<String, HttpError> {
            self.1.fetch_add(1, SeqCst);
            self.2.lock().unwrap().push(url.into());
            self.0.get(url)
        }
    }

    type Fetched = Arc<Mutex<Vec<String>>>;

    fn deferred_logged(
        inner: FakeHttp,
        retry: Duration,
    ) -> (DeferredHttp, mpsc::Receiver<()>, Arc<AtomicUsize>, Fetched) {
        let count = Arc::new(AtomicUsize::new(0));
        let fetched = Fetched::default();
        let (tx, rx) = mpsc::channel();
        let h = DeferredHttp::spawn(
            Box::new(Counting(inner, count.clone(), fetched.clone())),
            retry,
            Box::new(move || {
                let _ = tx.send(());
            }),
        );
        (h, rx, count, fetched)
    }

    fn deferred(
        inner: FakeHttp,
        retry: Duration,
    ) -> (DeferredHttp, mpsc::Receiver<()>, Arc<AtomicUsize>) {
        let (h, rx, count, _) = deferred_logged(inner, retry);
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
        let mut e = jakarta_engine(&h);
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

    const AL_JAKARTA_URL: &str =
        "https://api.aladhan.com/v1/calendar/2026/12?latitude=-6.21&longitude=106.85&method=20";
    const MQ_JAN_URL: &str = "https://api.myquran.com/v2/sholat/jadwal/1301/2027/01";

    /// A complete myquran month (same times every day).
    fn myquran_month(y: i32, m: u32) -> String {
        let days: Vec<String> = (1..=31)
            .map(|d| {
                format!(
                    r#"{{"tanggal":"x","imsak":"03:56","subuh":"04:06","terbit":"05:25","dhuha":"05:54","dzuhur":"11:45","ashar":"15:10","maghrib":"17:58","isya":"19:13","date":"{y}-{m:02}-{d:02}"}}"#
                )
            })
            .collect();
        format!(
            r#"{{"status":true,"data":{{"id":1301,"lokasi":"KOTA JAKARTA","daerah":"DKI JAKARTA","jadwal":[{}]}}}}"#,
            days.join(",")
        )
    }

    fn jakarta_engine(h: &DeferredHttp) -> Engine {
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
        e
    }

    /// Production on_batch (refresh, then drop the bodies) until no batch comes; returns
    /// how many batches ran.
    fn drive(e: &mut Engine, h: &DeferredHttp, batches: &mpsc::Receiver<()>) -> usize {
        let mut n = 0;
        while batches.recv_timeout(Duration::from_millis(500)).is_ok() {
            e.refresh_schedules(wib(1, 9, 0)).unwrap();
            h.clear_ready();
            n += 1;
            assert!(n < 20, "refresh/fetch loop does not settle");
        }
        n
    }

    #[test]
    fn aladhan_never_fetched_when_myquran_answers() {
        let http = FakeHttp::with(MQ_URL, &myquran_month(2026, 12))
            .and(MQ_JAN_URL, &myquran_month(2027, 1))
            .and(AL_JAKARTA_URL, ALADHAN_MAKKAH);
        let (h, batches, _, fetched) = deferred_logged(http, Duration::from_secs(900));
        let mut e = jakarta_engine(&h);
        drive(&mut e, &h, &batches);
        let fetched = fetched.lock().unwrap().clone();
        assert_eq!(fetched, [MQ_URL, MQ_JAN_URL]);
        assert_eq!(
            e.snapshot(wib(1, 9, 0)).unwrap().today.unwrap().source,
            Source::MyQuran
        );
    }

    #[test]
    fn aladhan_queued_only_after_myquran_failed() {
        let (h, batches, _, fetched) = deferred_logged(
            FakeHttp::with(AL_JAKARTA_URL, ALADHAN_MAKKAH),
            Duration::from_secs(900),
        );
        let mut e = jakarta_engine(&h);
        drive(&mut e, &h, &batches);
        let fetched = fetched.lock().unwrap().clone();
        let mq = fetched.iter().position(|u| u == MQ_URL).unwrap();
        let al = fetched.iter().position(|u| u == AL_JAKARTA_URL).unwrap();
        assert!(mq < al, "{fetched:?}");
    }

    #[test]
    fn incomplete_month_not_refetched_in_a_loop() {
        // The 2-day fixture never completes December: every refresh asks for it again.
        let (h, batches, _, fetched) =
            deferred_logged(FakeHttp::with(MQ_URL, MYQURAN), Duration::from_secs(900));
        let mut e = jakarta_engine(&h);
        drive(&mut e, &h, &batches);
        let fetched = fetched.lock().unwrap().clone();
        assert_eq!(
            fetched.iter().filter(|u| *u == MQ_URL).count(),
            1,
            "{fetched:?}"
        );
    }
}
