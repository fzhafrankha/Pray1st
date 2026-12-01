//! Rust -> Kotlin: static calls into `id.prayerreminder.app.Shell` from the `android_main` thread.
use std::sync::OnceLock;

use jni::objects::{JBooleanArray, JClass, JObject, JObjectArray, JString, JValue, JValueOwned};
use jni::{JNIEnv, JavaVM};
use slint::android::AndroidApp;

use crate::onboarding::{Popup, Prompt};

const SHELL_CLASS: &str = "id.prayerreminder.app.Shell";

/// `'static` so the permanently attached env (and its results) outlive one call.
static VM: OnceLock<JavaVM> = OnceLock::new();

/// This thread's (permanently attached) JNI env.
fn env(app: &AndroidApp) -> jni::errors::Result<JNIEnv<'static>> {
    let vm = VM.get_or_init(|| {
        // SAFETY: android-activity hands out the process JavaVM pointer.
        unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.expect("JavaVM pointer not null")
    });
    vm.attach_current_thread_permanently()
}

/// Calls static `Shell.<method>(activity, args...)`. A Java exception is logged and cleared.
/// An object result is a local ref owned by the caller.
pub fn call_shell(
    app: &AndroidApp,
    method: &str,
    sig: &str,
    args: &[JValue],
) -> jni::errors::Result<JValueOwned<'static>> {
    let mut env = env(app)?;
    let r = call(&mut env, app, method, sig, args);
    if env.exception_check()? {
        env.exception_describe()?;
        env.exception_clear()?;
    }
    r
}

fn call(
    env: &mut JNIEnv<'static>,
    app: &AndroidApp,
    method: &str,
    sig: &str,
    args: &[JValue],
) -> jni::errors::Result<JValueOwned<'static>> {
    // SAFETY: a global ref owned by NativeActivity; borrowed only, never deleted.
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    // Not FindClass: on this native thread it uses the system class loader, which lacks app classes.
    let loader = env
        .call_method(
            &activity,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            &[],
        )?
        .l()?;
    let loader = env.auto_local(loader);
    let name = env.new_string(SHELL_CLASS)?;
    let name = env.auto_local(name);
    let class = env
        .call_method(
            &*loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    let class = env.auto_local(JClass::from(class));
    let mut all = vec![JValue::Object(&activity)];
    all.extend_from_slice(args);
    env.call_static_method(&*class, method, sig, &all)
}

/// Opens `CaptureActivity` (camera intent) for capture `id` of the photo proof.
pub fn start_capture(app: &AndroidApp, jamak: bool, id: i64) -> jni::errors::Result<()> {
    call_shell(
        app,
        "startCapture",
        "(Landroid/app/Activity;ZJ)V",
        &[JValue::Bool(jamak.into()), JValue::Long(id)],
    )
    .map(drop)
}

/// Launchable apps as `(package, label)`.
pub fn installed_apps(app: &AndroidApp) -> Result<Vec<(String, String)>, jni::errors::Error> {
    let read = || -> jni::errors::Result<Vec<String>> {
        let arr = call_shell(
            app,
            "installedApps",
            "(Landroid/app/Activity;)[Ljava/lang/String;",
            &[],
        )?
        .l()?;
        let mut env = env(app)?;
        // Freed as we go: this thread never returns to Java, so local refs would pile up.
        let arr = env.auto_local(JObjectArray::from(arr));
        let n = env.get_array_length(&*arr)?;
        (0..n)
            .map(|i| {
                let s = env.get_object_array_element(&*arr, i)?;
                let s = env.auto_local(JString::from(s));
                Ok(env.get_string(&s)?.into())
            })
            .collect()
    };
    let flat = read().inspect_err(|e| log::error!("installedApps failed: {e}"))?;
    Ok(flat
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[pkg, label]| (pkg.clone(), label.clone()))
        .collect())
}

/// Runs one status tick so the notification and alarms follow changed settings.
pub fn tick(app: &AndroidApp) {
    if let Err(e) = call_shell(app, "tick", "(Landroid/app/Activity;)V", &[]) {
        log::error!("tick failed: {e}");
    }
}

/// Onboarding state `([accessibility, notifications, location, background location, battery,
/// device admin], exact alarms allowed, Xiaomi pop-up)`; `None` when the call fails (logged).
pub fn permission_state(app: &AndroidApp) -> Option<([bool; 6], bool, Popup)> {
    let read = || -> jni::errors::Result<[u8; 10]> {
        let arr = call_shell(app, "permissionState", "(Landroid/app/Activity;)[Z", &[])?.l()?;
        let env = env(app)?;
        let arr = env.auto_local(JBooleanArray::from(arr));
        let mut buf = [0u8; 10];
        let r = env.get_boolean_array_region(&*arr, 0, &mut buf);
        // A short array throws: never leave the exception pending on this attached thread.
        if env.exception_check()? {
            env.exception_clear()?;
        }
        r.map(|()| buf)
    };
    let [a, n, l, b, p, d, exact, xiaomi, known, allowed] = read()
        .inspect_err(|e| log::error!("permissionState failed: {e}"))
        .ok()?
        .map(|v| v != 0);
    let popup = match (xiaomi, known, allowed) {
        (false, ..) => Popup::NotXiaomi,
        (true, false, _) => Popup::Unknown,
        (true, true, true) => Popup::Allowed,
        (true, true, false) => Popup::Denied,
    };
    Some(([a, n, l, b, p, d], exact, popup))
}

/// Opens the system screen or permission dialog for onboarding step `key` (`onboarding::STEPS`).
pub fn request(app: &AndroidApp, key: &str) {
    let sig = "(Landroid/app/Activity;Ljava/lang/String;)V";
    if let Err(e) = call_with_strings(app, "request", sig, &[key]) {
        log::error!("request {key} failed: {e}");
    }
}

fn call_with_strings(
    app: &AndroidApp,
    method: &str,
    sig: &str,
    strs: &[&str],
) -> jni::errors::Result<()> {
    let env = env(app)?;
    let objs = strs
        .iter()
        .map(|s| Ok(env.auto_local(env.new_string(s)?)))
        .collect::<jni::errors::Result<Vec<_>>>()?;
    let args: Vec<JValue> = objs.iter().map(|o| JValue::Object(o)).collect();
    call_shell(app, method, sig, &args).map(drop)
}

/// Shows the first-run pop-up of step `key` (`Shell.prompt`); the answer comes back through
/// `Native.promptAnswer`, and "continue" opens the step's page from Kotlin.
pub fn prompt(app: &AndroidApp, key: &str, p: &Prompt) {
    let sig = "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
    let strs = [key, p.title, p.body, p.ok, p.later, p.extra];
    if let Err(e) = call_with_strings(app, "prompt", sig, &strs) {
        log::error!("prompt {key} failed: {e}");
    }
}

/// Closes the first-run pop-up without an answer (a lock started).
pub fn dismiss_prompt(app: &AndroidApp) {
    if let Err(e) = call_shell(app, "dismissPrompt", "(Landroid/app/Activity;)V", &[]) {
        log::error!("dismissPrompt failed: {e}");
    }
}

/// Kotlin pushes the system language and 12/24-hour setting (`Native.setDevice`).
pub fn sync_device(app: &AndroidApp) {
    if let Err(e) = call_shell(app, "syncDevice", "(Landroid/app/Activity;)V", &[]) {
        log::error!("syncDevice failed: {e}");
    }
}
