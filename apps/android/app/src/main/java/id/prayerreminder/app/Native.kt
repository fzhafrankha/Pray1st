package id.prayerreminder.app

/** JNI entry points into libprayer_android.so; the Rust side never lets a panic cross. */
object Native {
    init {
        System.loadLibrary("prayer_android")
    }

    external fun init(filesDir: String, deviceId: String)

    external fun isAppLocked(pkg: String): Boolean

    external fun setLocation(lat: Double, lon: Double)

    /** `[minTimeMs, minDistanceM, gpsTimeoutMs, gpsOneShotMs]` from config; null if the native side failed. */
    external fun locationRequest(): LongArray?

    /** Re-read schedules now (fetches whatever is missing or failed). */
    external fun refreshSchedules()

    /** Period of [refreshSchedules] ticks in ms; 0 if the native side failed. */
    external fun refreshIntervalMs(): Long

    /** Default network came up: retry failed schedule fetches and refresh. */
    external fun onNetworkAvailable()

    /**
     * One service wake (refresh when due, finalize ended windows), from a single snapshot:
     * `[title, text, countdownTargetMs (-1 = none), nextWakeMs]`, wall-clock ms; null only if
     * the JVM is out of memory.
     */
    external fun serviceState(guardActive: Boolean): Array<String>?

    /** Delay of the exact alarm retrying a blocked service start, ms; 0 = do not retry. */
    external fun blockedRetryMs(): Long

    external fun debugJump(cmd: String): String

    /**
     * "" when the photo proof is accepted (or [captureId] is stale and ignored), otherwise the
     * message shown on the lock screen.
     */
    external fun submitPhoto(captureId: Long, path: String, jamak: Boolean): String

    external fun captureCancelled(captureId: Long)

    /** Packages never locked on this device (launchers, keyboards, SystemUI, own app). */
    external fun setRuntimeAllowed(pkgs: Array<String>)

    /** Camera apps opened during the photo capture grace. */
    external fun setRuntimeCameraApps(pkgs: Array<String>)

    /** Device Admin text by key (`device_admin` explanation, `admin_disable` warning); "" if unknown. */
    external fun onboardingText(key: String): String
}
