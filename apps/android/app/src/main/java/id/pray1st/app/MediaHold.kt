package id.pray1st.app

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log

/**
 * Keeps other apps' media paused while a prayer is due (Rust `media_hold`: from the prayer
 * time until the photo proof or the end of the lock window; never in uzur or after jamak).
 * Pray1st takes the audio focus with AUDIOFOCUS_GAIN and plays nothing, so the player holding
 * the focus gets a permanent AUDIOFOCUS_LOSS: well-behaved players (Media3/ExoPlayer, YouTube,
 * Spotify, podcast apps, browsers' media sessions) pause and do not resume on their own. When a
 * player takes the focus back (the user pressed play), Pray1st asks for it again, at most once
 * per `media.refocus_min_secs`. Abandoning the focus at the end of the span resumes nothing:
 * a permanent loss is never followed by a gain for that player.
 *
 * Attributes (the documented choice): USAGE_MEDIA + CONTENT_TYPE_MUSIC with a permanent GAIN.
 * A transient gain (or another usage such as ASSISTANT) would give players a *transient* loss,
 * after which they resume as soon as the focus is abandoned; USAGE_MEDIA makes it a media-to-
 * media handover, so Android 12+ fades the old player out instead of ducking it.
 *
 * Limits: no new permission and no notification listener, so a player that ignores audio focus
 * keeps playing; a phone call keeps its focus (requests fail during a call, which is intended);
 * from Android 15 (target 35) a request only succeeds while Pray1st is on top (the lock screen)
 * or has a foreground service, so it is asked again on every tick, including when the lock
 * screen starts. A ducking-only loss (notification or navigation sound) is not fought.
 * Main thread only.
 */
object MediaHold {
    private const val TAG = "Pray1stKt"

    /** Handler token of a pending re-request. */
    private val RETRY = Any()
    private val main = Handler(Looper.getMainLooper())

    private var request: AudioFocusRequest? = null
    private var want = false
    private var held = false
    private var lastAsk = 0L
    private var minGapMs = 0L

    /** From the status tick: [hold] = Rust `media_hold`, [refocusMinMs] from config. */
    fun update(ctx: Context, hold: Boolean, refocusMinMs: Long) {
        minGapMs = refocusMinMs
        val am = ctx.applicationContext.getSystemService(AudioManager::class.java) ?: return
        if (hold) {
            want = true
            if (!held) ask(am)
        } else if (want) {
            want = false
            main.removeCallbacksAndMessages(RETRY)
            request?.let { am.abandonAudioFocusRequest(it) }
            held = false
            Log.i(TAG, "media hold: end")
        }
    }

    private fun focusRequest(am: AudioManager): AudioFocusRequest =
        request ?: AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build(),
            )
            .setWillPauseWhenDucked(false)
            .setAcceptsDelayedFocusGain(false)
            .setOnAudioFocusChangeListener({ change -> onChange(am, change) }, main)
            .build()
            .also { request = it }

    private fun ask(am: AudioManager) {
        main.removeCallbacksAndMessages(RETRY)
        val wait = lastAsk + minGapMs - SystemClock.elapsedRealtime()
        if (lastAsk > 0 && wait > 0) {
            main.postAtTime({ if (want && !held) ask(am) }, RETRY, SystemClock.uptimeMillis() + wait)
            return
        }
        lastAsk = SystemClock.elapsedRealtime()
        val r = am.requestAudioFocus(focusRequest(am))
        held = r == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        Log.i(TAG, "media hold: focus ${if (held) "granted" else "refused ($r)"}")
    }

    private fun onChange(am: AudioManager, change: Int) {
        when (change) {
            AudioManager.AUDIOFOCUS_GAIN -> held = true
            // Something started playing: take the focus back so it pauses again.
            AudioManager.AUDIOFOCUS_LOSS, AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                held = false
                Log.i(TAG, "media hold: focus lost ($change)")
                if (want) ask(am)
            }
            // AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK: a short sound (notification, navigation).
            else -> Unit
        }
    }
}
