package id.prayerreminder.app

/** JNI entry points into libprayer_android.so; the Rust side never lets a panic cross. */
object Native {
    init {
        System.loadLibrary("prayer_android")
    }

    external fun init(filesDir: String, deviceId: String)

    external fun isAppLocked(pkg: String): Boolean

    external fun setLocation(lat: Double, lon: Double)

    /** Default network came up: retry failed schedule fetches and refresh. */
    external fun onNetworkAvailable()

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
}
