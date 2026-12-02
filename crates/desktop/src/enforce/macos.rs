//! macOS enforcement with public AppKit only (no Accessibility, no Screen Recording):
//! `NSWorkspace` activation/launch notifications, `frontmostApplication`,
//! `runningApplications` and `NSRunningApplication.hide`. Apps are hidden, never terminated.
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{
    NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
};
use objc2_foundation::{NSNotification, NSOperationQueue, NSString};

use super::{Enforcer, FrontApp};
use crate::dview::GuardStatus;

#[derive(Default)]
pub struct MacEnforcer {
    /// Kept so the observers live as long as the enforcer (the process).
    observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

fn front_app(app: &NSRunningApplication) -> Option<FrontApp> {
    Some(FrontApp {
        id: app.bundleIdentifier()?.to_string(),
        regular: app.activationPolicy() == NSApplicationActivationPolicy::Regular,
    })
}

/// The `NSRunningApplication` a workspace notification is about.
fn notified_app(n: &NSNotification) -> Option<FrontApp> {
    let info = n.userInfo()?;
    // SAFETY: an AppKit constant, valid for the life of the process.
    let key: &NSString = unsafe { NSWorkspaceApplicationKey };
    let obj = info.objectForKey(key)?;
    let app = obj.downcast::<NSRunningApplication>().ok()?;
    front_app(&app)
}

/// How long after a hide request its outcome is read back.
const HIDE_CHECK: std::time::Duration = std::time::Duration::from_millis(500);
/// Hide requests per push: an app being activated by LaunchServices can unhide itself right
/// after the first request (seen with `open -a` on a hidden app).
const HIDE_TRIES: u32 = 3;

/// Requests the hide and logs the outcome once AppKit has applied it: on macOS 27
/// `-[NSRunningApplication hide]` answers NO even when the app does get hidden, so the
/// answer is not used.
fn hide_and_check(app: &Retained<NSRunningApplication>) {
    hide_try(app.clone(), 1);
}

fn hide_try(app: Retained<NSRunningApplication>, attempt: u32) {
    app.hide();
    slint::Timer::single_shot(HIDE_CHECK, move || {
        let ok = app.isHidden() || app.isTerminated();
        if !ok && attempt < HIDE_TRIES {
            return hide_try(app, attempt + 1);
        }
        let id = app
            .bundleIdentifier()
            .map_or_else(String::new, |s| s.to_string());
        log::info!("enforce: hide {id} {}", if ok { "ok" } else { "failed" });
    });
}

impl Enforcer for MacEnforcer {
    fn start(&mut self, on_front: Box<dyn Fn(FrontApp)>) -> GuardStatus {
        // "Restart the guard" after it already runs: no second set of observers.
        if !self.observers.is_empty() {
            return GuardStatus::Active;
        }
        let on_front: Rc<dyn Fn(FrontApp)> = Rc::from(on_front);
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let queue = NSOperationQueue::mainQueue();
        // SAFETY: AppKit constants, valid for the life of the process.
        let names = unsafe {
            [
                NSWorkspaceDidActivateApplicationNotification,
                NSWorkspaceDidLaunchApplicationNotification,
            ]
        };
        for name in names {
            let f = on_front.clone();
            let block = RcBlock::new(move |n: NonNull<NSNotification>| {
                let run = std::panic::AssertUnwindSafe(|| {
                    // SAFETY: AppKit passes a valid notification for the call's duration.
                    if let Some(app) = notified_app(unsafe { n.as_ref() }) {
                        f(app);
                    }
                });
                if std::panic::catch_unwind(run).is_err() {
                    log::error!("enforce: front callback panicked");
                }
            });
            // SAFETY: registered on the main thread with the main queue, so the block (not
            // `Send`) only ever runs on the main thread.
            let obs = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    None,
                    Some(&queue),
                    &block,
                )
            };
            self.observers.push(obs);
        }
        GuardStatus::Active
    }

    fn frontmost(&self) -> Option<FrontApp> {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        front_app(&app)
    }

    fn sweep(&self, locked: &dyn Fn(&str) -> bool) -> usize {
        let apps: Vec<_> = NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|a| !a.isHidden())
            .filter(|a| front_app(a).is_some_and(|f| f.regular && locked(&f.id)))
            .collect();
        for a in &apps {
            hide_and_check(a);
        }
        apps.len()
    }

    fn push_away(&self, id: &str) -> bool {
        let apps =
            NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id));
        for a in apps.iter() {
            hide_and_check(&a);
        }
        if apps.is_empty() {
            log::info!("enforce: hide {id} failed");
        }
        !apps.is_empty()
    }
    fn can_detect_front(&self) -> bool {
        true
    }
}
