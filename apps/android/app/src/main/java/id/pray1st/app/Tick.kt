package id.pray1st.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.View
import android.widget.RemoteViews
import androidx.core.app.NotificationCompat
import java.util.concurrent.Executors

/**
 * The status tick, run in-process (no foreground service: user decision, a foreground service
 * lists the app in the shade's active apps, whose "Stop" unbinds the lock guard). Every tick
 * (alarm, boot/time change, app opened, guard (dis)connected, settings changed, proof accepted)
 * refreshes schedules when due, re-pushes the runtime allow-list, posts the non-removable status
 * notification, arms the next exact alarm and re-judges the app in front. The countdown ticks
 * in SystemUI (chronometer), never by re-posting every second.
 */
object Tick {
    const val CHANNEL_ID = "prayer"
    private const val NOTIFICATION_ID = 1
    private const val TAG = "Pray1stKt"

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
        val title = state?.getOrNull(0) ?: fallbackTitle(ctx)
        val text = state?.getOrNull(1).orEmpty()
        val target = state?.getOrNull(2)?.toLongOrNull() ?: -1
        val action = state?.getOrNull(4).orEmpty()
        val tap = PendingIntent.getActivity(
            ctx, 0, Intent().setClassName(ctx.packageName, "android.app.NativeActivity"),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        // Figma 18: title and countdown on one line, then the text. The countdown ticks in
        // SystemUI (Chronometer), never by re-posting every second.
        val content = RemoteViews(ctx.packageName, R.layout.notification_status).apply {
            setTextViewText(R.id.title, title)
            setTextViewText(R.id.text, text)
            if (target >= 0) {
                val base = SystemClock.elapsedRealtime() + (target - System.currentTimeMillis())
                setChronometer(R.id.countdown, base, null, true)
                setChronometerCountDown(R.id.countdown, true)
                setViewVisibility(R.id.countdown, View.VISIBLE)
            } else {
                setViewVisibility(R.id.countdown, View.GONE)
            }
        }
        return NotificationCompat.Builder(ctx, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat)
            // Title and text also stay as plain fields: screen readers, the lock screen
            // (redacted) and the shade's compact rows read them.
            .setContentTitle(title)
            .setContentText(text)
            .setCustomContentView(content)
            .setCustomBigContentView(content)
            .setStyle(NotificationCompat.DecoratedCustomViewStyle())
            // App icon and action text in the app's action colour (light/dark resource).
            .setColor(ctx.getColor(R.color.action))
            .setContentIntent(tap)
            // User decision: the notification cannot be removed. Ongoing blocks the swipe up to
            // API 33; from API 34 Android lets users dismiss any non-call notification, so a
            // dismissal runs a tick (AlarmReceiver), which posts it again at once.
            .setOngoing(true)
            .setDeleteIntent(
                PendingIntent.getBroadcast(
                    ctx, 2, Intent(ctx, AlarmReceiver::class.java),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                ),
            )
            .setOnlyAlertOnce(true)
            // Header "Pray1st · sekarang": the post time, not the countdown target.
            .setShowWhen(true)
            .apply {
                if (action.isNotEmpty()) {
                    // Only while the photo proof can be taken: opens the lock screen, which
                    // takes the photo (or first asks about jamak).
                    val proof = PendingIntent.getActivity(
                        ctx, 1,
                        Intent(ctx, CaptureActivity::class.java)
                            .putExtra(CaptureActivity.EXTRA_FROM_NOTIFICATION, true)
                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                    )
                    addAction(R.drawable.ic_stat, action, proof)
                }
            }
            .build()
    }
}
