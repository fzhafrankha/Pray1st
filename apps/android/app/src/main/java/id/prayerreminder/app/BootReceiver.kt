package id.prayerreminder.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

/**
 * Boot, app update, clock/zone changes and exact alarms granted (API 31+): restart the service,
 * which re-arms the alarm.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Log.i(TAG, "boot/time ${intent.action}")
        PrayerService.start(context)
    }

    private companion object {
        const val TAG = "PrayerKt"
    }
}
