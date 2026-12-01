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
}
