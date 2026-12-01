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
 * config-derived minTime/minDistance. GPS is asked for one single, time-boxed fix when no fresh
 * fix arrived within the config timeout; it is never continuous.
 */
object Locator {
    private const val TAG = "PrayerKt"
    private var started = false
    private var fallbackArmed = false
    private var freshFixSeen = false
    private var freshWindowMs = 0L
    private var gpsDelayMs = 0L
    private var oneShotWindowMs = 0L
    private val main = Handler(Looper.getMainLooper())

    /** One instance per registration: LocationManager keys registrations by listener (API 30+). */
    private class Listener : LocationListener {
        override fun onLocationChanged(location: Location) = deliver(location)

        @Deprecated("Deprecated in API 29")
        override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) = Unit
        override fun onProviderEnabled(provider: String) = Unit
        override fun onProviderDisabled(provider: String) = Unit
    }

    private fun deliver(l: Location) {
        // The passive provider and getLastKnownLocation replay old fixes: only a fresh one
        // cancels the GPS fallback.
        val ageMs = (SystemClock.elapsedRealtimeNanos() - l.elapsedRealtimeNanos) / 1_000_000
        if (LocationPolicy.isFresh(ageMs, freshWindowMs)) freshFixSeen = true
        Native.setLocation(l.latitude, l.longitude)
    }

    private fun granted(ctx: Context, perm: String) =
        ctx.checkSelfPermission(perm) == PackageManager.PERMISSION_GRANTED

    @Synchronized
    fun start(ctx: Context) {
        val fine = granted(ctx, Manifest.permission.ACCESS_FINE_LOCATION)
        if (started) {
            // COARSE came first and FINE was granted later: GPS is allowed now.
            if (fine) armGpsFallback(ctx)
            return
        }
        if (!fine && !granted(ctx, Manifest.permission.ACCESS_COARSE_LOCATION)) return
        val req = Native.locationRequest()
        if (req == null || req.size < 4) {
            Log.e(TAG, "location tuning unavailable")
            return
        }
        val (minTimeMs, minDistanceM, timeoutMs, oneShotMs) = req
        freshWindowMs = timeoutMs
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
                lm.requestLocationUpdates(p, minTimeMs, minDistanceM.toFloat(), Listener(), Looper.getMainLooper())
                registered = true
            }
        } catch (e: SecurityException) {
            Log.e(TAG, "location permission revoked: $e")
        }
        if (!registered) return
        started = true
        oneShotWindowMs = oneShotMs
        gpsDelayMs = timeoutMs
        Log.i(TAG, "location started providers=$providers minTimeMs=$minTimeMs minDistanceM=$minDistanceM")
        if (fine) armGpsFallback(ctx)
    }

    /** Schedules the one-shot once per process. */
    private fun armGpsFallback(ctx: Context) {
        if (fallbackArmed) return
        fallbackArmed = true
        val app = ctx.applicationContext
        main.postDelayed({ gpsOneShot(app) }, gpsDelayMs)
    }

    private fun gpsOneShot(ctx: Context) {
        if (!LocationPolicy.gpsFallbackNeeded(hasFine = true, freshFixSeen = freshFixSeen)) return
        val lm = ctx.getSystemService(LocationManager::class.java)
        val once = Listener()
        Log.i(TAG, "location: no fresh fix in ${gpsDelayMs}ms, one-shot gps (max ${oneShotWindowMs}ms)")
        try {
            lm.requestSingleUpdate(LocationManager.GPS_PROVIDER, once, Looper.getMainLooper())
            // Expiry: without it an indoor one-shot keeps the GPS radio on until a fix arrives.
            main.postDelayed({
                lm.removeUpdates(once)
                Log.i(TAG, "location: gps one-shot window closed")
            }, oneShotWindowMs)
        } catch (e: SecurityException) {
            Log.e(TAG, "gps one-shot refused: $e")
        } catch (e: IllegalArgumentException) {
            Log.e(TAG, "no gps provider: $e")
        }
    }
}
