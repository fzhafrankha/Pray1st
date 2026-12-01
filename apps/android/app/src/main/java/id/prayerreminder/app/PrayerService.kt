package id.prayerreminder.app

import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/**
 * Foreground service (type specialUse) holding the ongoing countdown notification and keeping
 * the process alive. Every start (alarm, boot/time change, app opened, guard (dis)connected)
 * refreshes schedules when due, re-pushes the runtime allow-list, rebuilds the notification,
 * arms the next exact alarm and re-judges the app in front. The countdown ticks in SystemUI
 * (chronometer), never by re-posting every second.
 */
class PrayerService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        Native.onAlarm()
        RuntimeAllow.push(this)
        try {
            // ServiceCompat passes the type only on API 34+, where it is enforced.
            ServiceCompat.startForeground(
                this, NOTIFICATION_ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE,
            )
            Log.i(TAG, "fgs started")
        } catch (e: Exception) {
            // e.g. a sticky restart in the background (API 31+): the next alarm retries.
            Log.w(TAG, "fgs start blocked: $e")
        }
        Alarms.schedule(this, Native.nextWakeMillis())
        LockService.instance?.recheck()
        return START_STICKY
    }

    private fun notification(): Notification {
        val lines = Native.notificationLines(LockService.instance != null)
        val target = Native.countdownTargetMillis()
        val tap = PendingIntent.getActivity(
            this, 0, Intent().setClassName(packageName, "android.app.NativeActivity"),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle(lines?.getOrNull(0) ?: getString(R.string.app_name))
            .setContentText(lines?.getOrNull(1).orEmpty())
            .setContentIntent(tap)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .apply {
                if (target >= 0) {
                    setWhen(target).setShowWhen(true).setUsesChronometer(true).setChronometerCountDown(true)
                } else {
                    setShowWhen(false)
                }
            }
            .build()
    }

    companion object {
        const val CHANNEL_ID = "prayer"
        private const val NOTIFICATION_ID = 1

        /** Delay of the alarm that retries a blocked start (alarm broadcasts may start an FGS). */
        private const val BLOCKED_RETRY_MS = 1_000L
        private const val TAG = "PrayerKt"

        fun start(ctx: Context) {
            try {
                ContextCompat.startForegroundService(ctx, Intent(ctx, PrayerService::class.java))
            } catch (e: Exception) {
                // ForegroundServiceStartNotAllowedException (API 31+) from a background start.
                Log.w(TAG, "fgs start blocked: $e")
                Alarms.schedule(ctx, System.currentTimeMillis() + BLOCKED_RETRY_MS)
            }
        }
    }
}
