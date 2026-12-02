//! macOS notifications through `UNUserNotificationCenter` (needs the app bundle: without a
//! bundle id the framework throws, so every entry point checks it first).
use std::ptr::NonNull;
use std::sync::OnceLock;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::{NSBundle, NSError, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};

use super::{Notice, PermState};

/// `UNErrorCodeNotificationsNotAllowed`.
const NOT_ALLOWED: isize = 1;

static ON_CLICK: OnceLock<fn()> = OnceLock::new();

fn center() -> Option<Retained<UNUserNotificationCenter>> {
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        log::warn!("notify: no app bundle, notifications off");
        return None;
    }
    Some(UNUserNotificationCenter::currentNotificationCenter())
}

/// Runs `f` and logs instead of unwinding into an Objective-C caller.
fn guarded(what: &str, f: impl FnOnce()) {
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err() {
        log::error!("notify: {what} panicked");
    }
}

pub fn post(n: &Notice) {
    let Some(center) = center() else {
        return;
    };
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&n.title));
    content.setBody(&NSString::from_str(&n.body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    let id = match n.key {
        Some(k) => format!("{:?}-{}-{:?}", n.kind, k.date, k.prayer),
        None => format!("{:?}", n.kind),
    };
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&id),
        &content,
        None,
    );
    let done = RcBlock::new(move |err: *mut NSError| {
        guarded("post", || {
            // SAFETY: null or a valid NSError for the call's duration.
            match unsafe { err.as_ref() } {
                None => log::info!("notify: posted {id}"),
                Some(e) if e.code() == NOT_ALLOWED => log::info!("notify: denied"),
                Some(e) => log::warn!("notify: post failed {}", e.localizedDescription()),
            }
        })
    });
    center.addNotificationRequest_withCompletionHandler(&request, Some(&done));
}

fn state(s: UNAuthorizationStatus) -> PermState {
    match s {
        UNAuthorizationStatus::NotDetermined => PermState::Unknown,
        UNAuthorizationStatus::Denied => PermState::Denied,
        _ => PermState::Granted,
    }
}

pub fn permission(done: Box<dyn FnOnce(PermState) + Send>) {
    let Some(center) = center() else {
        return done(PermState::Denied);
    };
    let done = std::sync::Mutex::new(Some(done));
    let block = RcBlock::new(move |s: NonNull<UNNotificationSettings>| {
        guarded("permission", || {
            // SAFETY: valid settings for the call's duration.
            let st = state(unsafe { s.as_ref() }.authorizationStatus());
            if let Some(f) = done.lock().unwrap_or_else(|p| p.into_inner()).take() {
                f(st);
            }
        })
    });
    center.getNotificationSettingsWithCompletionHandler(&block);
}

pub fn request_permission(done: Box<dyn FnOnce(PermState) + Send>) {
    let Some(center) = center() else {
        return done(PermState::Denied);
    };
    let done = std::sync::Mutex::new(Some(done));
    let block = RcBlock::new(move |granted: Bool, _err: *mut NSError| {
        guarded("request", || {
            let st = if granted.as_bool() {
                PermState::Granted
            } else {
                PermState::Denied
            };
            if let Some(f) = done.lock().unwrap_or_else(|p| p.into_inner()).take() {
                f(st);
            }
        })
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &block,
    );
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no ivars, no Drop.
    #[unsafe(super(NSObject))]
    #[name = "Pray1stNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// Banners also while Pray1st is the active app (the lock window is).
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            handler: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            handler.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            _response: &UNNotificationResponse,
            handler: &block2::DynBlock<dyn Fn()>,
        ) {
            guarded("click", || {
                if let Some(f) = ON_CLICK.get().copied()
                    && let Err(e) = slint::invoke_from_event_loop(f)
                {
                    log::error!("notify: click lost: {e}");
                }
            });
            handler.call(());
        }
    }
);

/// Installs the delegate (clicks and banners while active); call on the main thread.
pub fn on_click(f: fn()) {
    let _ = ON_CLICK.set(f);
    let Some(center) = center() else {
        return;
    };
    // SAFETY: plain NSObject subclass init.
    let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The center holds its delegate weakly: keep it for the life of the process.
    std::mem::forget(delegate);
}
