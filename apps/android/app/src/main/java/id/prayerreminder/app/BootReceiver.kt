package id.prayerreminder.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

/**
 * Boot, app update, clock/zone changes and exact alarms granted (API 31+): one [Tick], which
 * re-arms the alarm.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Log.i(TAG, "boot/time ${intent.action}")
        val pending = goAsync()
        Tick.run(context) { pending.finish() }
    }

    private companion object {
        const val TAG = "PrayerKt"
    }
}
