package id.prayerreminder.app

/** JNI entry points into libprayer_android.so; the Rust side never lets a panic cross. */
object Native {
    init {
        System.loadLibrary("prayer_android")
    }

    external fun init(filesDir: String, deviceId: String)

    external fun isAppLocked(pkg: String): Boolean

    external fun setLocation(lat: Double, lon: Double)

    external fun debugJump(cmd: String): String

    /** "" when the photo proof is accepted, otherwise the message shown on the lock screen. */
    external fun submitPhoto(path: String, jamak: Boolean): String

    external fun captureCancelled()
}
