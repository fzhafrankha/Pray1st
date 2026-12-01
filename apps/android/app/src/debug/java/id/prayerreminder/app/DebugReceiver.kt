package id.prayerreminder.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

/**
 * Debug builds only: `--es loc <lat>,<lon>`, `--es jump <lock|prelock|proof|end|reset|+N|-N>`
 * and `--ez stop_service true`.
 */
class DebugReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.hasExtra("stop_service")) {
            // Test hook: leaves the app without a foreground service (blocked-start checks).
            context.stopService(Intent(context, PrayerService::class.java))
            Log.i(TAG, "PrayerService stopped")
            return
        }
        intent.getStringExtra("loc")?.let { loc ->
            val parts = loc.split(",").mapNotNull { it.trim().toDoubleOrNull() }
            if (parts.size == 2) {
                Native.setLocation(parts[0], parts[1])
                Log.i(TAG, "setLocation ${parts[0]},${parts[1]}")
            } else {
                Log.w(TAG, "bad loc: $loc")
            }
        }
        intent.getStringExtra("jump")?.let { Log.i(TAG, "debugJump: ${Native.debugJump(it)}") }
        // The clock or region moved: a lock may now apply to the app already in front.
        LockService.instance?.recheck()
        // ...and the notification countdown and the next alarm move with it.
        PrayerService.start(context)
    }

    private companion object {
        const val TAG = "PrayerKt"
    }
}
