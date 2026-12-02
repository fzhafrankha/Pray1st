package id.pray1st.app

/** JNI entry points into libpray1st_android.so; the Rust side never lets a panic cross. */
object Native {
    init {
        System.loadLibrary("pray1st_android")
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
     * One status tick (refresh when due, finalize ended windows), from a single snapshot:
     * `[title, text, countdownTargetMs (-1 = none), nextWakeMs, action ("" = none), name,
     * prayerAt, countdownLabel, lockLine, progressPermille (-1 = none), progressStart,
     * progressEnd, body, proof ("1" = action takes the photo), repostInMs (-1 = none),
     * countdownFormat, link ("1" = collapsed action link), mediaHold ("1" = hold the audio
     * focus), refocusMinMs]`, wall-clock ms; null only if the JVM is out of memory.
     */
    external fun serviceState(guardActive: Boolean): Array<String>?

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

    /**
     * Text in the app's language by key (`device_admin` explanation, `admin_disable` warning,
     * `app_name`, `channel`); "" if unknown.
     */
    external fun text(key: String): String

    /** System language (`Locale.language`) and the 12/24-hour setting: language and clock format. */
    external fun setDevice(language: String, is24Hour: Boolean)

    /** The notification's "open to take the photo" was tapped: the lock screen takes it over. */
    external fun requestProof()
}
