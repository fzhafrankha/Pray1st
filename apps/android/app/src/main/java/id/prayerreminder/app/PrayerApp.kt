package id.prayerreminder.app

import android.app.Application
import android.provider.Settings

/** Sole caller of Native.init: the Engine exists before any Activity, Service or Receiver. */
class PrayerApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Native.init(
            filesDir.absolutePath,
            Settings.Secure.getString(contentResolver, Settings.Secure.ANDROID_ID),
        )
        Net.start(this)
    }
}
