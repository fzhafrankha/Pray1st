package id.prayerreminder.app

import android.app.Activity
import android.content.Intent

/** Static entry points the Rust UI (android_main thread) calls via JNI. */
object Shell {
    @JvmStatic
    fun startCapture(activity: Activity, jamak: Boolean, captureId: Long) {
        activity.startActivity(
            Intent(activity, CaptureActivity::class.java)
                .putExtra(CaptureActivity.EXTRA_JAMAK, jamak)
                .putExtra(CaptureActivity.EXTRA_CAPTURE_ID, captureId)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK),
        )
    }

    /** Launchable apps as a flat `[package, label, package, label, ...]` array, one entry per package. */
    @JvmStatic
    fun installedApps(activity: Activity): Array<String> {
        val pm = activity.packageManager
        val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        @Suppress("DEPRECATION")
        val found = pm.queryIntentActivities(launcher, 0)
        return found.distinctBy { it.activityInfo.packageName }
            .flatMap { listOf(it.activityInfo.packageName, it.loadLabel(pm).toString()) }
            .toTypedArray()
    }

    /** Settings changed: the notification countdown and exact alarms must follow the new lead minutes. */
    @JvmStatic
    fun restartService(activity: Activity) = PrayerService.start(activity)
}
