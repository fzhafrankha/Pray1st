package id.prayerreminder.app

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.provider.MediaStore
import android.util.Log
import androidx.core.content.FileProvider
import java.io.File

/**
 * Invisible bridge to the system camera: ACTION_IMAGE_CAPTURE into
 * files/capture/pending-<captureId>.jpg (never the gallery), then hands the file to Rust and
 * returns to the NativeActivity. Survives process death: the restored instance only waits for
 * onActivityResult. Each capture has its own file, so a late result from an older capture can
 * neither overwrite nor submit a newer photo; Rust ignores it by id.
 */
class CaptureActivity : Activity() {
    private val captureId get() = intent.getLongExtra(EXTRA_CAPTURE_ID, -1)
    private val pending get() = File(filesDir, "capture/pending-$captureId.jpg")

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return
        // Trampoline of the notification action: the lock screen starts the capture itself
        // (it holds the capture id and the jamak choice).
        if (intent.getBooleanExtra(EXTRA_FROM_NOTIFICATION, false)) {
            Native.requestProof()
            startActivity(
                Intent().setClassName(packageName, "android.app.NativeActivity")
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            finish()
            return
        }
        pending.parentFile?.mkdirs()
        pending.delete()
        val uri = FileProvider.getUriForFile(this, "$packageName.files", pending)
        val camera = Intent(MediaStore.ACTION_IMAGE_CAPTURE)
            .putExtra(MediaStore.EXTRA_OUTPUT, uri)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        if (camera.resolveActivity(packageManager) == null) {
            Log.w(TAG, "no camera app")
            Native.captureCancelled(captureId)
            finish()
            return
        }
        @Suppress("DEPRECATION")
        startActivityForResult(camera, REQUEST_CAPTURE)
    }

    // The Activity Result API needs androidx.activity; a plain Activity keeps the shim small.
    @Suppress("OVERRIDE_DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode != REQUEST_CAPTURE) return
        val file = pending
        val id = captureId
        if (resultCode == RESULT_OK && file.length() > 0) {
            val jamak = intent.getBooleanExtra(EXTRA_JAMAK, false)
            // Decoding a full-size photo is too slow for the main thread.
            val app = applicationContext
            Thread {
                // Accepted: the lock is over, so the notification must stop asking for a photo.
                if (Native.submitPhoto(id, file.absolutePath, jamak).isEmpty()) Tick.run(app)
            }.start()
        } else {
            file.delete()
            Native.captureCancelled(id)
        }
        startActivity(
            Intent().setClassName(packageName, "android.app.NativeActivity")
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
        finish()
    }

    companion object {
        const val EXTRA_JAMAK = "jamak"
        const val EXTRA_CAPTURE_ID = "capture_id"
        const val EXTRA_FROM_NOTIFICATION = "from_notification"
        private const val REQUEST_CAPTURE = 1
        private const val TAG = "PrayerKt"
    }
}
