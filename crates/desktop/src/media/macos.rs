//! macOS: `MRMediaRemoteSendCommand(kMRPause)` from the private MediaRemote framework, loaded
//! at run time (allowed outside the App Store; may stop working in a later macOS). Only PAUSE
//! is sent; without the framework or symbol nothing else is tried (media keys would toggle).
use std::ffi::{c_char, c_int, c_void};

const FRAMEWORK: &std::ffi::CStr =
    c"/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote";
const SYMBOL: &std::ffi::CStr = c"MRMediaRemoteSendCommand";
/// `kMRPause` (not `kMRTogglePlayPause` = 2).
const MR_PAUSE: u32 = 1;
const RTLD_LAZY: c_int = 1;

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

type SendCommand = unsafe extern "C" fn(u32, *const c_void) -> bool;

pub fn pause_all() -> usize {
    // SAFETY: dlopen/dlsym with valid C strings; the handle stays loaded (never dlclose'd).
    let send = unsafe {
        let h = dlopen(FRAMEWORK.as_ptr(), RTLD_LAZY);
        if h.is_null() {
            None
        } else {
            let f = dlsym(h, SYMBOL.as_ptr());
            // SAFETY: MRMediaRemoteSendCommand(MRCommand, CFDictionaryRef options) -> Boolean.
            (!f.is_null()).then(|| std::mem::transmute::<*mut c_void, SendCommand>(f))
        }
    };
    let Some(send) = send else {
        log::info!("media: pause unavailable");
        return 0;
    };
    // SAFETY: a null options dictionary is allowed.
    let ok = unsafe { send(MR_PAUSE, std::ptr::null()) };
    if !ok {
        log::info!("media: pause unavailable");
        return 0;
    }
    log::info!("media: paused 1");
    1
}
