//! macOS: `MRMediaRemoteSendCommand(kMRPause)` from the private MediaRemote framework, loaded
//! at run time (allowed outside the App Store; may stop working in a later macOS). Only PAUSE
//! is sent; without the framework or symbol nothing else is tried (media keys would toggle).
//! The play state comes from `MRMediaRemoteGetNowPlayingApplicationPID` / `…IsPlaying`; since
//! macOS 15.4 they answer 0 / false to apps outside Apple, so an unknown state pauses anyway.
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::mpsc;
use std::time::Duration;

use block2::{DynBlock, RcBlock};

const FRAMEWORK: &CStr = c"/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote";
/// `kMRPause` (not `kMRTogglePlayPause` = 2).
const MR_PAUSE: u32 = 1;
const RTLD_LAZY: c_int = 1;
/// How long a play-state answer is waited for.
const STATE_WAIT: Duration = Duration::from_secs(1);

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
}

type SendCommand = unsafe extern "C" fn(u32, *const c_void) -> bool;
type GetPid = unsafe extern "C" fn(*mut c_void, &DynBlock<dyn Fn(c_int)>);
type GetPlaying = unsafe extern "C" fn(*mut c_void, &DynBlock<dyn Fn(u8)>);

/// A MediaRemote function, `None` when the framework or the symbol is missing.
fn symbol(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: dlopen/dlsym with valid C strings; the handle stays loaded (never dlclose'd).
    unsafe {
        let h = dlopen(FRAMEWORK.as_ptr(), RTLD_LAZY);
        if h.is_null() {
            return None;
        }
        let f = dlsym(h, name.as_ptr());
        (!f.is_null()).then_some(f)
    }
}

/// Calls an async MediaRemote getter and waits for its answer.
fn ask<T: Send + 'static>(
    name: &CStr,
    call: impl FnOnce(*mut c_void, mpsc::Sender<T>),
) -> Option<T> {
    let f = symbol(name)?;
    let (tx, rx) = mpsc::channel();
    call(f, tx);
    rx.recv_timeout(STATE_WAIT).ok()
}

/// `Some(playing)` when a now-playing app is known; `None` when MediaRemote does not tell.
pub(super) fn is_playing() -> Option<bool> {
    // SAFETY (both calls): the documented-by-use signatures `(dispatch_queue_t, block)`; the
    // block is copied by MediaRemote and may run after the wait gave up (the send then fails).
    let queue = unsafe { dispatch_get_global_queue(0, 0) };
    let pid = ask(c"MRMediaRemoteGetNowPlayingApplicationPID", |f, tx| {
        let block = RcBlock::new(move |pid: c_int| {
            let _ = tx.send(pid);
        });
        unsafe { std::mem::transmute::<*mut c_void, GetPid>(f)(queue, &block) }
    })?;
    if pid <= 0 {
        return None;
    }
    ask(
        c"MRMediaRemoteGetNowPlayingApplicationIsPlaying",
        |f, tx| {
            let block = RcBlock::new(move |b: u8| {
                let _ = tx.send(b != 0);
            });
            unsafe { std::mem::transmute::<*mut c_void, GetPlaying>(f)(queue, &block) }
        },
    )
}

fn send_pause() -> bool {
    let Some(f) = symbol(c"MRMediaRemoteSendCommand") else {
        return false;
    };
    // SAFETY: MRMediaRemoteSendCommand(MRCommand, CFDictionaryRef options) -> Boolean; a null
    // options dictionary is allowed.
    unsafe { std::mem::transmute::<*mut c_void, SendCommand>(f)(MR_PAUSE, std::ptr::null()) }
}

pub fn pause_all() -> usize {
    if !send_pause() {
        log::info!("media: pause unavailable");
        return 0;
    }
    log::info!("media: paused 1");
    1
}

/// Pauses again unless the now-playing app is known to be paused (repeated every
/// `repause_secs`, so only a known playing app is logged).
pub fn repause() -> usize {
    match is_playing() {
        Some(false) => 0,
        Some(true) => {
            let ok = send_pause();
            log::info!("media: repaused {}", if ok { "1" } else { "unavailable" });
            usize::from(ok)
        }
        None => usize::from(send_pause()),
    }
}
