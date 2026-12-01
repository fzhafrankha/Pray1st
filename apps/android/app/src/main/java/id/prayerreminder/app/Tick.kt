package id.prayerreminder.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.core.app.NotificationCompat
import java.util.concurrent.Executors

/**
 * The status tick, run in-process (no foreground service: user decision, a foreground service
 * lists the app in the shade's active apps, whose "Stop" unbinds the lock guard). Every tick
 * (alarm, boot/time change, app opened, guard (dis)connected, settings changed, proof accepted)
 * refreshes schedules when due, re-pushes the runtime allow-list, posts the dismissable status
 * notification, arms the next exact alarm and re-judges the app in front. The countdown ticks
 * in SystemUI (chronometer), never by re-posting every second.
 */
object Tick {
    const val CHANNEL_ID = "prayer"
    private const val NOTIFICATION_ID = 1
    private const val TAG = "PrayerKt"

    /** One worker: ticks never overlap and never block the main thread (DB, package queries). */
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /** [done] runs after the tick on the worker thread (a receiver's `goAsync().finish()`). */
    fun run(context: Context, done: () -> Unit = {}) {
        val ctx = context.applicationContext
        worker.execute {
            try {
                Shell.pushDevice(ctx)
                val state = Native.serviceState(LockService.instance != null)
                val nm = ctx.getSystemService(NotificationManager::class.java)
                // Re-created every tick: the channel name follows the app's language.
                nm.createNotificationChannel(
                    NotificationChannel(CHANNEL_ID, Native.text("channel"), NotificationManager.IMPORTANCE_LOW),
                )
                nm.notify(NOTIFICATION_ID, notification(ctx, state))
                RuntimeAllow.push(ctx)
                val nextWake = state?.getOrNull(3)?.toLongOrNull()
                if (nextWake != null) Alarms.schedule(ctx, nextWake) else Log.e(TAG, "no next wake")
            } finally {
                // The guard keeps its state on the main thread.
                main.post { LockService.instance?.recheck() }
                done()
            }
        }
    }

    /** App name in the app's language; the resource (system language) only if the JNI fails. */
    private fun fallbackTitle(ctx: Context): String =
        runCatching { Native.text("app_name") }.getOrNull()?.takeIf { it.isNotEmpty() }
            ?: ctx.getString(R.string.app_name)

    private fun notification(ctx: Context, state: Array<String>?): Notification {
        val target = state?.getOrNull(2)?.toLongOrNull() ?: -1
        val tap = PendingIntent.getActivity(
            ctx, 0, Intent().setClassName(ctx.packageName, "android.app.NativeActivity"),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return NotificationCompat.Builder(ctx, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle(state?.getOrNull(0) ?: fallbackTitle(ctx))
            .setContentText(state?.getOrNull(1).orEmpty())
            .setContentIntent(tap)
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
}
