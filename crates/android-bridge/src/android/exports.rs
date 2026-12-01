//! JNI exports for `object Native` (Kotlin). Every body runs inside `catch_unwind`.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use chrono::Utc;
use jni::JNIEnv;
use jni::objects::{JObject, JObjectArray, JString};
use jni::sys::{jboolean, jdouble, jint, jlong, jlongArray, jobjectArray, jstring};
use prayer_core::{Config, RegionChange, UreqHttp};

use super::PROMPT_ANSWER;
use super::init_logging;
use crate::app::{APP, App, ServiceState, app, lock_decision};
use crate::config::{AndroidConfig, location_request};
use crate::i18n::{self, K, Loc, device_loc};
use crate::net::DeferredHttp;
use crate::onboarding::Answer;
use prayer_core::Language;

/// Runs `f`; a panic is logged and replaced by `default` so it never reaches the JVM.
fn guard<T>(name: &str, default: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        log::error!("{name} panicked");
        default
    })
}

fn jstr(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_else(|e| {
        log::warn!("jni string unreadable ({e}), using \"\"");
        String::new()
    })
}

/// Reads a `String[]`; unreadable elements are skipped (logged).
fn jstrs(env: &mut JNIEnv, arr: &JObjectArray) -> Vec<String> {
    let len = env.get_array_length(arr).unwrap_or_else(|e| {
        log::warn!("jni array unreadable ({e}), using []");
        0
    });
    (0..len)
        .filter_map(|i| match env.get_object_array_element(arr, i) {
            // Freed per element: a long list must not exhaust the local reference table.
            Ok(o) => Some(jstr(env, &env.auto_local(JString::from(o)))),
            Err(e) => {
                log::warn!("jni array element {i} unreadable ({e}), skipped");
                None
            }
        })
        .collect()
}

/// `s` as a Java string; null only if the JVM cannot allocate even "".
fn new_jstring(name: &str, env: &mut JNIEnv, s: String) -> jstring {
    guard(name, std::ptr::null_mut(), || {
        env.new_string(s)
            .or_else(|_| env.new_string(""))
            .map_or(std::ptr::null_mut(), JString::into_raw)
    })
}

/// Current language and clock format; the device's own without an `App`.
fn loc() -> Loc {
    app().map_or_else(|| device_loc(Language::System), App::loc)
}

/// The Engine's HTTP: fetches run on its worker thread, never under the Engine mutex.
static NET: OnceLock<DeferredHttp> = OnceLock::new();

/// Worker batch done: refresh with the fetched bodies, then drop them (kept while there is
/// no `App` to consume them).
fn on_batch() {
    let Some(a) = app() else { return };
    a.refresh_schedules(a.now());
    if let Some(n) = NET.get() {
        n.clear_ready();
    }
}

fn spawn_net() -> DeferredHttp {
    let timeout = Config::embedded().schedule.http_timeout_secs;
    let mins = AndroidConfig::embedded().schedule.retry_failed_after_mins;
    DeferredHttp::spawn(
        Box::new(UreqHttp::new(timeout)),
        Duration::from_secs(mins as u64 * 60),
        Box::new(on_batch),
    )
}

/// Creates the process `App` once. Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_init(
    mut env: JNIEnv,
    _this: JObject,
    files_dir: JString,
    device_id: JString,
) {
    guard("init", (), || {
        init_logging();
        if APP.get().is_some() {
            return;
        }
        let files = jstr(&mut env, &files_dir);
        let id = jstr(&mut env, &device_id);
        let net = NET.get_or_init(spawn_net).clone();
        match App::new(Path::new(&files), &id, Box::new(net), Utc::now()) {
            Ok(a) => {
                let snap = a.engine().snapshot(a.now());
                let region = snap
                    .ok()
                    .and_then(|s| s.region)
                    .map_or("none".into(), |r| r.key());
                let _ = APP.set(a);
                log::info!("engine ready region={region}");
            }
            Err(e) => log::error!("engine init failed: {e}"),
        }
    })
}

/// Default network became available (ConnectivityManager thread): retry failed fetches now.
/// Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_onNetworkAvailable(
    _env: JNIEnv,
    _this: JObject,
) {
    guard("onNetworkAvailable", (), || {
        if let Some(n) = NET.get() {
            n.reset_failures();
        }
        if let Some(a) = app() {
            a.refresh_schedules(a.now());
        }
    })
}

/// Periodic refresh tick (Kotlin handler): re-reads schedules unless an alarm already did
/// within `refresh_interval_mins`, queueing fetches for anything missing or failed.
/// Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_refreshSchedules(
    _env: JNIEnv,
    _this: JObject,
) {
    guard("refreshSchedules", (), || {
        if let Some(a) = app() {
            a.refresh_if_due(a.now());
        }
    })
}

/// Period of the Kotlin refresh tick, ms. Panic default: 0 (Kotlin then does not schedule).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_refreshIntervalMs(
    _env: JNIEnv,
    _this: JObject,
) -> jlong {
    guard("refreshIntervalMs", 0, || {
        AndroidConfig::embedded().schedule.refresh_interval_mins * 60_000
    })
}

/// One status tick (`Tick.kt`): schedule refresh when due, then a single snapshot (which also
/// finalizes ended windows) gives `[title, text, countdownTargetMs, nextWakeMs]`, times in
/// device wall-clock ms (countdown -1 = none). No `App` or panic default:
/// `[<app name>, "", "-1", <real now + refresh_interval_mins>]`; null only if the JVM
/// cannot allocate the array.
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_serviceState(
    mut env: JNIEnv,
    _this: JObject,
    guard_active: jboolean,
) -> jobjectArray {
    let fallback = || {
        let mins = AndroidConfig::embedded().schedule.refresh_interval_mins;
        let wake = Utc::now() + chrono::Duration::minutes(mins);
        ServiceState::fallback(wake, device_loc(Language::System)).lines()
    };
    let lines = guard("serviceState", fallback(), || match app() {
        Some(a) => a.service_tick(a.now(), guard_active != 0).lines(),
        None => fallback(),
    });
    guard("serviceState", std::ptr::null_mut(), || {
        let Ok(arr) = env.new_object_array(lines.len() as i32, "java/lang/String", JObject::null())
        else {
            return std::ptr::null_mut();
        };
        for (i, line) in lines.into_iter().enumerate() {
            let Ok(s) = env.new_string(line) else {
                return std::ptr::null_mut();
            };
            if env
                .set_object_array_element(&arr, i as i32, env.auto_local(s))
                .is_err()
            {
                return std::ptr::null_mut();
            }
        }
        arr.into_raw()
    })
}

/// `[minTimeMs, minDistanceM, gpsTimeoutMs, gpsOneShotMs]` for the Kotlin `Locator`.
/// Panic default: null (Kotlin then does not register).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_locationRequest(
    env: JNIEnv,
    _this: JObject,
) -> jlongArray {
    guard("locationRequest", std::ptr::null_mut(), || {
        let a = AndroidConfig::embedded();
        let (time_ms, dist_m) = location_request(&Config::embedded(), &a);
        let vals = [
            time_ms,
            dist_m,
            a.location.gps_timeout_secs * 1000,
            a.location.gps_one_shot_secs * 1000,
        ];
        let Ok(arr) = env.new_long_array(vals.len() as i32) else {
            return std::ptr::null_mut();
        };
        if env.set_long_array_region(&arr, 0, &vals).is_err() {
            return std::ptr::null_mut();
        }
        arr.into_raw()
    })
}

/// Lock decision for a foreground package. Panic default: true (fail-closed).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_isAppLocked(
    mut env: JNIEnv,
    _this: JObject,
    pkg: JString,
) -> jboolean {
    guard("isAppLocked", 1, || {
        let pkg = jstr(&mut env, &pkg);
        let locked = lock_decision(app().map(|a| a.engine().is_app_locked(&pkg, a.now())));
        // Debug: the foreground app is private; the logger (Info) drops it in every build.
        log::debug!("isAppLocked({pkg}) -> {locked}");
        jboolean::from(locked)
    })
}

/// Location fix from the OS. Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_setLocation(
    _env: JNIEnv,
    _this: JObject,
    lat: jdouble,
    lon: jdouble,
) {
    guard("setLocation", (), || {
        let Some(a) = app() else {
            return log::error!("location dropped: no engine");
        };
        match a.engine().set_location(lat, lon, a.now()) {
            // Coordinates stay out of logcat; the region key is coarse enough.
            Ok(RegionChange::Changed(r)) => log::info!("location -> changed {}", r.key()),
            Ok(RegionChange::Unchanged) => log::info!("location -> unchanged"),
            Err(e) => log::warn!("location rejected: {e}"),
        }
    })
}

/// Debug clock jump (`lock|prelock|proof|end|reset|+N|-N`); returns the log line.
/// Panic default: empty string.
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_debugJump(
    mut env: JNIEnv,
    _this: JObject,
    cmd: JString,
) -> jstring {
    let line = guard("debugJump", String::new(), || {
        let cmd = jstr(&mut env, &cmd);
        let line = app().map_or_else(
            || format!("debug jump={cmd} ignored"),
            |a| a.debug_jump(&cmd),
        );
        log::info!("{line}");
        line
    });
    new_jstring("debugJump", &mut env, line)
}

/// Photo proof from `CaptureActivity` (background thread): `""` when accepted or ignored as
/// stale (`id` is not the current capture), else the user-facing message.
/// Panic default: the "could not save the proof" message.
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_submitPhoto(
    mut env: JNIEnv,
    _this: JObject,
    id: jlong,
    path: JString,
    jamak: jboolean,
) -> jstring {
    let failed = device_loc(Language::System).t(K::SaveFailed).to_string();
    let msg = guard("submitPhoto", failed.clone(), || {
        let path = jstr(&mut env, &path);
        let Some(a) = app() else {
            log::error!("proof dropped: no engine");
            return failed;
        };
        a.submit_photo(id, Path::new(&path), jamak != 0, a.now())
            .and_then(Result::err)
            .map_or_else(String::new, |k| a.loc().t(k).to_string())
    });
    new_jstring("submitPhoto", &mut env, msg)
}

/// Capture `id` closed without a photo (or no camera app); ignored when stale.
/// Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_captureCancelled(
    _env: JNIEnv,
    _this: JObject,
    id: jlong,
) {
    guard("captureCancelled", (), || {
        if let Some(a) = app() {
            a.cancel_capture(id);
        }
    })
}

/// Launchers, IMEs, SystemUI, own package (Kotlin `RuntimeAllow`) → never locked.
/// Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_setRuntimeAllowed(
    mut env: JNIEnv,
    _this: JObject,
    pkgs: JObjectArray,
) {
    guard("setRuntimeAllowed", (), || {
        let pkgs = jstrs(&mut env, &pkgs);
        let Some(a) = app() else {
            return log::error!("runtime allowed dropped: no engine");
        };
        log::info!("runtime allowed: {} pkgs [{}]", pkgs.len(), pkgs.join(", "));
        a.engine().set_runtime_allowed(pkgs);
    })
}

/// Camera apps that answer ACTION_IMAGE_CAPTURE → open during the photo capture grace.
/// Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_setRuntimeCameraApps(
    mut env: JNIEnv,
    _this: JObject,
    pkgs: JObjectArray,
) {
    guard("setRuntimeCameraApps", (), || {
        let pkgs = jstrs(&mut env, &pkgs);
        let Some(a) = app() else {
            return log::error!("runtime camera dropped: no engine");
        };
        log::info!("runtime camera: [{}]", pkgs.join(", "));
        a.engine().set_runtime_camera_apps(pkgs);
    })
}

/// Text Kotlin shows verbatim in the current language (`device_admin` explanation,
/// `admin_disable` warning, `app_name`, `channel`); "" for an unknown key.
/// Panic default: empty string.
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_text(
    mut env: JNIEnv,
    _this: JObject,
    key: JString,
) -> jstring {
    let text = guard("text", String::new(), || {
        let key = jstr(&mut env, &key);
        i18n::kotlin_text(loc(), &key)
            .unwrap_or_default()
            .to_string()
    });
    new_jstring("text", &mut env, text)
}

/// System language (`Locale.getDefault().language`) and `DateFormat.is24HourFormat` (R1, R2).
/// Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_setDevice(
    mut env: JNIEnv,
    _this: JObject,
    language: JString,
    h24: jboolean,
) {
    guard("setDevice", (), || {
        let language = jstr(&mut env, &language);
        i18n::set_device(&language, h24 != 0);
    })
}

/// The first-run pop-up was answered (1 continue, 0 later, 2 App info: ask again).
/// Panic default: no-op (logged).
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_prayerreminder_app_Native_promptAnswer(
    _env: JNIEnv,
    _this: JObject,
    answer: jint,
) {
    guard("promptAnswer", (), || {
        *PROMPT_ANSWER.lock().unwrap_or_else(|p| p.into_inner()) = Some(Answer::from_code(answer));
    })
}
