//! Rust -> Kotlin: static calls into `id.prayerreminder.app.Shell` from the `android_main` thread.
use std::sync::OnceLock;

use jni::objects::{JClass, JObject, JObjectArray, JString, JValue, JValueOwned};
use jni::{JNIEnv, JavaVM};
use slint::android::AndroidApp;

const SHELL_CLASS: &str = "id.prayerreminder.app.Shell";

/// `'static` so the permanently attached env (and its results) outlive one call.
static VM: OnceLock<JavaVM> = OnceLock::new();

/// Calls static `Shell.<method>(activity, args...)`. A Java exception is logged and cleared.
/// An object result is a local ref owned by the caller.
pub fn call_shell(
    app: &AndroidApp,
    method: &str,
    sig: &str,
    args: &[JValue],
) -> jni::errors::Result<JValueOwned<'static>> {
    let vm = match VM.get() {
        Some(vm) => vm,
        None => VM.get_or_init(|| {
            // SAFETY: android-activity hands out the process JavaVM pointer.
            unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.expect("JavaVM pointer not null")
        }),
    };
    let mut env = vm.attach_current_thread_permanently()?;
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

/// Launchable apps as `(package, label)`; empty when the call fails.
pub fn installed_apps(app: &AndroidApp) -> Vec<(String, String)> {
    let read = || -> jni::errors::Result<Vec<String>> {
        let arr = call_shell(
            app,
            "installedApps",
            "(Landroid/app/Activity;)[Ljava/lang/String;",
            &[],
        )?
        .l()?;
        let arr = JObjectArray::from(arr);
        let vm = VM.get().expect("set by call_shell");
        let mut env = vm.attach_current_thread_permanently()?;
        let n = env.get_array_length(&arr)?;
        (0..n)
            .map(|i| {
                let s = env.get_object_array_element(&arr, i)?;
                Ok(env.get_string(&JString::from(s))?.into())
            })
            .collect()
    };
    let flat = read().unwrap_or_else(|e| {
        log::error!("installedApps failed: {e}");
        Vec::new()
    });
    flat.as_chunks::<2>()
        .0
        .iter()
        .map(|[pkg, label]| (pkg.clone(), label.clone()))
        .collect()
}

/// Restarts `PrayerService` so the notification and alarms follow changed settings.
pub fn restart_service(app: &AndroidApp) {
    if let Err(e) = call_shell(app, "restartService", "(Landroid/app/Activity;)V", &[]) {
        log::error!("restartService failed: {e}");
    }
}
