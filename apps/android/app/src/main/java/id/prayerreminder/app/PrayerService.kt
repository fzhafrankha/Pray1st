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
        val state = Native.serviceState(LockService.instance != null)
        try {
            // ServiceCompat passes the type only on API 34+, where it is enforced.
            ServiceCompat.startForeground(
                this, NOTIFICATION_ID, notification(state), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE,
            )
            Log.i(TAG, "fgs started")
        } catch (e: Exception) {
            // e.g. a sticky restart in the background (API 31+): the next alarm retries.
            Log.w(TAG, "fgs start blocked: $e")
        }
        RuntimeAllow.push(this)
        val nextWake = state?.getOrNull(3)?.toLongOrNull()
        if (nextWake != null) Alarms.schedule(this, nextWake) else Log.e(TAG, "no next wake")
        LockService.instance?.recheck()
        return START_STICKY
    }

    private fun notification(state: Array<String>?): Notification {
        val target = state?.getOrNull(2)?.toLongOrNull() ?: -1
        val tap = PendingIntent.getActivity(
            this, 0, Intent().setClassName(packageName, "android.app.NativeActivity"),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle(state?.getOrNull(0) ?: getString(R.string.app_name))
            .setContentText(state?.getOrNull(1).orEmpty())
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
        private const val TAG = "PrayerKt"

        fun start(ctx: Context) {
            try {
                ContextCompat.startForegroundService(ctx, Intent(ctx, PrayerService::class.java))
            } catch (e: Exception) {
                // ForegroundServiceStartNotAllowedException (API 31+) from a background start.
                // Only an exact alarm's broadcast may start the service, so an inexact retry
                // would be refused again (wake loop) and would replace the real next alarm.
                val retryMs = Native.blockedRetryMs()
                if (retryMs > 0 && Alarms.canBeExact(ctx)) {
                    Log.w(TAG, "fgs start blocked: $e")
                    Alarms.schedule(ctx, System.currentTimeMillis() + retryMs)
                } else {
                    Log.w(TAG, "fgs start blocked: $e (no retry: exact alarms not allowed)")
                }
            }
        }
    }
}
