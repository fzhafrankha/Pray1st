package id.prayerreminder.app

import android.app.Application
import android.app.Activity
import android.app.NotificationChannel
import android.app.NotificationManager
import android.os.Bundle
import android.provider.Settings

/** Sole caller of Native.init: the Engine exists before any Activity, Service or Receiver. */
class PrayerApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Native.init(
            filesDir.absolutePath,
            Settings.Secure.getString(contentResolver, Settings.Secure.ANDROID_ID),
        )
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(PrayerService.CHANNEL_ID, getString(R.string.channel_prayer), NotificationManager.IMPORTANCE_LOW),
        )
        Net.start(this)
        Locator.start(this)
        // Resume = the user may just have granted location: start (idempotent) right away.
        registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityResumed(activity: Activity) = Locator.start(activity)

            override fun onActivityCreated(a: Activity, b: Bundle?) = Unit
            // A visible Activity may always start the foreground service.
            override fun onActivityStarted(a: Activity) = PrayerService.start(a)
            override fun onActivityPaused(a: Activity) = Unit
            override fun onActivityStopped(a: Activity) = Unit
            override fun onActivitySaveInstanceState(a: Activity, b: Bundle) = Unit
            override fun onActivityDestroyed(a: Activity) = Unit
        })
    }
}
