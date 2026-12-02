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
import androidx.core.os.HandlerCompat
import java.util.concurrent.Executors

/**
 * The status tick, run in-process (no foreground service: user decision, a foreground service
 * lists the app in the shade's active apps, whose "Stop" unbinds the lock guard). Every tick
 * (alarm, boot/time change, app opened, guard (dis)connected, settings changed, proof accepted)
 * refreshes schedules when due, re-pushes the runtime allow-list, posts the non-removable status
 * notification, arms the next exact alarm, holds or releases the audio focus ([MediaHold]) and
 * re-judges the app in front. The countdown ticks
 * in SystemUI (chronometer), never by re-posting every second.
 */
object Tick {
    const val CHANNEL_ID = "prayer"
    private const val NOTIFICATION_ID = 1
    private const val TAG = "Pray1stKt"

    /** Progress is sent in permille. */
    private const val PROGRESS_MAX = 1000

    /** Handler token of the pending progress repost. */
    private val REPOST = Any()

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
                // The progress line moves only when posted again: during the lock before the
                // prayer time, tick again while the process lives (no alarm; the exact alarm
                // at the prayer time ends the span).
                main.removeCallbacksAndMessages(REPOST)
                val repost = state?.getOrNull(14)?.toLongOrNull() ?: -1
                if (repost > 0) HandlerCompat.postDelayed(main, { run(ctx) }, REPOST, repost)
                // From the prayer time until the proof or the window end: other media paused.
                val hold = state?.getOrNull(17) == "1"
                val refocusMs = state?.getOrNull(18)?.toLongOrNull() ?: 0
                main.post { MediaHold.update(ctx, hold, refocusMs) }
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
        // Indices: Native.serviceState (Rust ServiceState::lines).
        val line = { i: Int -> state?.getOrNull(i).orEmpty() }
        val title = state?.getOrNull(0) ?: fallbackTitle(ctx)
        val text = line(1)
        val target = line(2).toLongOrNull() ?: -1
        val action = line(4)
        val progress = line(9).toIntOrNull() ?: -1
        val tap = PendingIntent.getActivity(
            ctx, 0, Intent().setClassName(ctx.packageName, "android.app.NativeActivity"),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        // The countdown ticks in SystemUI (Chronometer), never by re-posting every second.
        // The format pads it to "00:14:00" (Figma); the tick reposts when the padding changes.
        val format = line(15).ifEmpty { "%s" }
        val countdown = { v: RemoteViews ->
            if (target >= 0) {
                val base = SystemClock.elapsedRealtime() + (target - System.currentTimeMillis())
                v.setChronometer(R.id.countdown, base, format, true)
                v.setChronometerCountDown(R.id.countdown, true)
            }
        }
        val shown = { v: RemoteViews, id: Int, on: Boolean ->
            v.setViewVisibility(id, if (on) View.VISIBLE else View.GONE)
        }
        val proof = PendingIntent.getActivity(
            ctx, 1,
            Intent(ctx, CaptureActivity::class.java)
                .putExtra(CaptureActivity.EXTRA_FROM_NOTIFICATION, true)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        // "Buka untuk mengambil foto" (only while the photo proof can be taken) opens the lock
        // screen, which takes the photo (or first asks about jamak); "Buka pengingat" opens the
        // app.
        val takesProof = line(13) == "1"
        // Collapsed (Figma 2:104): title and countdown on one line, the text, and the proof
        // action as a link ("Buka untuk mengambil foto  ›") once the photo can be taken.
        val link = line(16) == "1" && action.isNotEmpty()
        val small = RemoteViews(ctx.packageName, R.layout.notification_status).apply {
            setTextViewText(R.id.title, title)
            setTextViewText(R.id.text, text)
            countdown(this)
            shown(this, R.id.countdown, target >= 0)
            shown(this, R.id.action, link)
            if (link) {
                setTextViewText(R.id.action, "$action  ›")
                setOnClickPendingIntent(R.id.action, proof)
            }
        }
        // Expanded (Figma 6:54).
        val big = RemoteViews(ctx.packageName, R.layout.notification_expanded).apply {
            setTextViewText(R.id.name, line(5).ifEmpty { title })
            setTextViewText(R.id.prayer_at, line(6))
            shown(this, R.id.prayer_at, line(6).isNotEmpty())
            countdown(this)
            setTextViewText(R.id.countdown_label, line(7))
            shown(this, R.id.countdown_box, target >= 0)
            setTextViewText(R.id.lock_line, line(8))
            shown(this, R.id.lock_row, line(8).isNotEmpty())
            if (progress >= 0) setProgressBar(R.id.progress, PROGRESS_MAX, progress, false)
            setTextViewText(R.id.progress_start, line(10))
            setTextViewText(R.id.progress_end, line(11))
            shown(this, R.id.progress_box, progress >= 0)
            setTextViewText(R.id.body, line(12))
            shown(this, R.id.body, line(12).isNotEmpty())
            setTextViewText(R.id.action, action)
            shown(this, R.id.action, action.isNotEmpty())
            if (action.isNotEmpty()) setOnClickPendingIntent(R.id.action, if (takesProof) proof else tap)
        }
        return NotificationCompat.Builder(ctx, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat)
            // Title and text also stay as plain fields: screen readers, the lock screen
            // (redacted) and the shade's compact rows read them.
            .setContentTitle(title)
            .setContentText(text)
            .setCustomContentView(small)
            .setCustomBigContentView(big)
            .setStyle(NotificationCompat.DecoratedCustomViewStyle())
            // App icon in the app's action colour (light/dark resource).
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
            .build()
    }
}
