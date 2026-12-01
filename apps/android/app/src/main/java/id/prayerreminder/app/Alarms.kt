package id.prayerreminder.app

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.core.app.AlarmManagerCompat
import java.time.Instant

/**
 * One pending wake-up for [PrayerService], replaced on every reschedule. Exact + allow-while-idle
 * pierces Doze, and an exact alarm's broadcast may start a foreground service (API 31+).
 */
object Alarms {
    private const val TAG = "PrayerKt"

    fun canBeExact(ctx: Context): Boolean =
        AlarmManagerCompat.canScheduleExactAlarms(ctx.getSystemService(AlarmManager::class.java))

    fun schedule(ctx: Context, atMillis: Long) {
        val am = ctx.getSystemService(AlarmManager::class.java)
        val pi = PendingIntent.getBroadcast(
            ctx, 0, Intent(ctx, AlarmReceiver::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        if (AlarmManagerCompat.canScheduleExactAlarms(am)) {
            AlarmManagerCompat.setExactAndAllowWhileIdle(am, AlarmManager.RTC_WAKEUP, atMillis, pi)
        } else {
            AlarmManagerCompat.setAndAllowWhileIdle(am, AlarmManager.RTC_WAKEUP, atMillis, pi)
            Log.w(TAG, "exact alarms not allowed: inexact alarm")
        }
        Log.i(TAG, "alarm at ${Instant.ofEpochMilli(atMillis)}")
    }
}

class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = PrayerService.start(context)
}
