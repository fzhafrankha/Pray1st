package id.prayerreminder.app

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log

/**
 * Significant-change location without Play Services: NETWORK (else GPS) + PASSIVE updates with
 * config-derived minTime/minDistance. GPS is only asked for one single fix when nothing came
 * in within the config timeout; it is never continuous.
 */
object Locator {
    private const val TAG = "Prayer"
    private var started = false
    private var gotFix = false
    private var gpsTimeoutMs = 0L
    private val main = Handler(Looper.getMainLooper())

    private val listener = object : LocationListener {
        override fun onLocationChanged(location: Location) {
            // Only a fresh fix cancels the GPS fallback; the passive provider replays stale ones.
            val ageMs = (SystemClock.elapsedRealtimeNanos() - location.elapsedRealtimeNanos) / 1_000_000
            if (ageMs in 0 until gpsTimeoutMs) gotFix = true
            deliver(location)
        }

        @Deprecated("Deprecated in API 29")
        override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) = Unit
        override fun onProviderEnabled(provider: String) = Unit
        override fun onProviderDisabled(provider: String) = Unit
    }

    private fun deliver(l: Location) {
        Native.setLocation(l.latitude, l.longitude)
    }

    private fun granted(ctx: Context, perm: String) =
        ctx.checkSelfPermission(perm) == PackageManager.PERMISSION_GRANTED

    @Synchronized
    fun start(ctx: Context) {
        if (started) return
        val fine = granted(ctx, Manifest.permission.ACCESS_FINE_LOCATION)
        if (!fine && !granted(ctx, Manifest.permission.ACCESS_COARSE_LOCATION)) return
        val req = Native.locationRequest()
        if (req == null || req.size < 3) {
            Log.e(TAG, "location tuning unavailable")
            return
        }
        val (minTimeMs, minDistanceM, timeoutMs) = req
        gpsTimeoutMs = timeoutMs
        val lm = ctx.applicationContext.getSystemService(LocationManager::class.java)
        val providers = buildList {
            if (lm.isProviderEnabled(LocationManager.NETWORK_PROVIDER)) {
                add(LocationManager.NETWORK_PROVIDER)
            } else if (fine) {
                add(LocationManager.GPS_PROVIDER)
            }
            add(LocationManager.PASSIVE_PROVIDER)
        }
        var registered = false
        try {
            providers.mapNotNull { lm.getLastKnownLocation(it) }.maxByOrNull { it.time }?.let { deliver(it) }
            for (p in providers) {
                lm.requestLocationUpdates(p, minTimeMs, minDistanceM.toFloat(), listener, Looper.getMainLooper())
                registered = true
            }
        } catch (e: SecurityException) {
            Log.e(TAG, "location permission revoked: $e")
        }
        if (!registered) return
        started = true
        Log.i(TAG, "location started providers=$providers minTimeMs=$minTimeMs minDistanceM=$minDistanceM")
        if (fine) scheduleGpsFallback(lm, timeoutMs)
    }

    /** One-shot GPS only when nothing arrived before the timeout (spec 6.3). */
    private fun scheduleGpsFallback(lm: LocationManager, timeoutMs: Long) {
        main.postDelayed({
            if (gotFix) return@postDelayed
            Log.i(TAG, "location: no fix in ${timeoutMs}ms, one-shot gps")
            try {
                lm.requestSingleUpdate(LocationManager.GPS_PROVIDER, listener, Looper.getMainLooper())
            } catch (e: SecurityException) {
                Log.e(TAG, "gps one-shot refused: $e")
            } catch (e: IllegalArgumentException) {
                Log.e(TAG, "no gps provider: $e")
            }
        }, timeoutMs)
    }
}
