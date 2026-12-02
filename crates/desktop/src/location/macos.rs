//! macOS CoreLocation (main thread): kilometre accuracy, updates only after moving
//! `significant_change_km`; the permission dialog comes from the bundle (`DLocUsage`).
use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_location::{
    CLAuthorizationStatus, CLLocation, CLLocationManager, CLLocationManagerDelegate,
    kCLLocationAccuracyKilometer,
};
use objc2_foundation::{NSArray, NSError, NSObjectProtocol};

use super::{Fix, OsLocState};

struct Handlers {
    on_fix: Box<dyn Fn(Fix)>,
    on_state: Box<dyn Fn(OsLocState)>,
}

thread_local! {
    static HANDLERS: RefCell<Option<Handlers>> = const { RefCell::new(None) };
    static MANAGER: RefCell<Option<(Retained<CLLocationManager>, Retained<Delegate>)>> =
        const { RefCell::new(None) };
}

/// Runs `f` and logs instead of unwinding into CoreLocation.
fn guarded(what: &str, f: impl FnOnce()) {
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err() {
        log::error!("location: {what} panicked");
    }
}

fn state(s: CLAuthorizationStatus) -> OsLocState {
    match s {
        CLAuthorizationStatus::NotDetermined => OsLocState::Unknown,
        CLAuthorizationStatus::Denied | CLAuthorizationStatus::Restricted => OsLocState::Denied,
        _ => OsLocState::Authorized,
    }
}

/// Reports the permission and starts updates once allowed.
fn on_authorization(m: &CLLocationManager) {
    // SAFETY: plain property reads/calls on a live manager, on the main thread.
    let st = state(unsafe { m.authorizationStatus() });
    if st == OsLocState::Authorized {
        unsafe { m.startUpdatingLocation() };
    }
    HANDLERS.with(|h| {
        if let Some(h) = h.borrow().as_ref() {
            (h.on_state)(st);
        }
    });
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no ivars, no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "Pray1stLocationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl CLLocationManagerDelegate for Delegate {
        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn did_update(&self, _m: &CLLocationManager, locations: &NSArray<CLLocation>) {
            guarded("update", || {
                let Some(last) = locations.lastObject() else {
                    return;
                };
                // SAFETY: a plain struct read from a live CLLocation.
                let c = unsafe { last.coordinate() };
                HANDLERS.with(|h| {
                    if let Some(h) = h.borrow().as_ref() {
                        (h.on_fix)((c.latitude, c.longitude));
                    }
                });
            });
        }

        #[unsafe(method(locationManager:didFailWithError:))]
        fn did_fail(&self, _m: &CLLocationManager, error: &NSError) {
            guarded("fail", || log::info!("location: os error {}", error.code()));
        }

        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn did_change(&self, m: &CLLocationManager) {
            guarded("authorization", || on_authorization(m));
        }
    }
);

/// Starts CoreLocation on the main thread; `on_state` also reports the initial permission.
pub fn start(on_fix: Box<dyn Fn(Fix)>, on_state: Box<dyn Fn(OsLocState)>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return log::error!("location: start off the main thread");
    };
    HANDLERS.with(|h| *h.borrow_mut() = Some(Handlers { on_fix, on_state }));
    // SAFETY: main thread; plain init of an NSObject subclass and of CLLocationManager.
    let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(mtm), init] };
    let m = unsafe { CLLocationManager::new() };
    let km = pray1st_core::Config::embedded()
        .location
        .significant_change_km;
    unsafe {
        m.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        m.setDesiredAccuracy(kCLLocationAccuracyKilometer);
        m.setDistanceFilter(km * 1000.0);
    }
    // The delegate also reports the current status right after it is set; asking once more
    // covers systems that do not.
    on_authorization(&m);
    MANAGER.with(|g| *g.borrow_mut() = Some((m, delegate)));
}

/// Shows the system dialog when the permission is not decided yet.
pub fn request() {
    MANAGER.with(|g| {
        if let Some((m, _)) = g.borrow().as_ref() {
            // SAFETY: main thread (the manager lives in a main-thread thread-local).
            unsafe { m.requestWhenInUseAuthorization() };
        }
    });
}

pub fn settings_url() -> &'static str {
    "x-apple.systempreferences:com.apple.preference.security?Privacy_LocationServices"
}
