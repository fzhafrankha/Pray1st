package id.prayerreminder.app

import android.Manifest
import android.app.Activity
import android.app.NotificationManager
import android.app.admin.DevicePolicyManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.util.Log

/** Static entry points the Rust UI (android_main thread) calls via JNI. */
object Shell {
    private const val TAG = "PrayerKt"
    private const val PERMISSION_REQUEST = 1

    /** Onboarding keys whose runtime-permission dialog was already shown in this process. */
    private val asked = mutableSetOf<String>()

    @JvmStatic
    fun startCapture(activity: Activity, jamak: Boolean, captureId: Long) {
        activity.startActivity(
            Intent(activity, CaptureActivity::class.java)
                .putExtra(CaptureActivity.EXTRA_JAMAK, jamak)
                .putExtra(CaptureActivity.EXTRA_CAPTURE_ID, captureId)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK),
        )
    }

    /** Launchable apps as a flat `[package, label, package, label, ...]` array, one entry per package. */
    @JvmStatic
    fun installedApps(activity: Activity): Array<String> {
        val pm = activity.packageManager
        val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        @Suppress("DEPRECATION")
        val found = pm.queryIntentActivities(launcher, 0)
        return found.distinctBy { it.activityInfo.packageName }
            .flatMap { listOf(it.activityInfo.packageName, it.loadLabel(pm).toString()) }
            .toTypedArray()
    }

    /** Settings changed: the notification countdown and exact alarms must follow the new lead minutes. */
    @JvmStatic
    fun restartService(activity: Activity) = PrayerService.start(activity)

    private fun granted(ctx: Context, perm: String) =
        ctx.checkSelfPermission(perm) == PackageManager.PERMISSION_GRANTED

    /**
     * Onboarding state, in `onboarding.rs` order: accessibility, notifications, location,
     * background location, battery, device admin, exact alarms allowed.
     */
    @JvmStatic
    fun permissionState(activity: Activity): BooleanArray {
        val lock = ComponentName(activity, LockService::class.java)
        // Stored as `pkg/.Short` or `pkg/full.Name`: compare parsed component names. Switched on
        // but not bound (e.g. "Stop" in active apps, API 33+, which Android does not undo) is
        // reported as off, so Home asks the user to switch it off and on again.
        val a11y = Settings.Secure.getString(activity.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES)
            .orEmpty().split(':').any { ComponentName.unflattenFromString(it) == lock } && LockService.instance != null
        val notifications = if (Build.VERSION.SDK_INT >= 33) {
            granted(activity, Manifest.permission.POST_NOTIFICATIONS)
        } else {
            activity.getSystemService(NotificationManager::class.java).areNotificationsEnabled()
        }
        val location = granted(activity, Manifest.permission.ACCESS_COARSE_LOCATION)
        // Before API 29 the foreground grant covers the background too.
        val background = if (Build.VERSION.SDK_INT >= 29) {
            granted(activity, Manifest.permission.ACCESS_BACKGROUND_LOCATION)
        } else {
            location
        }
        val battery = activity.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(activity.packageName)
        val admin = activity.getSystemService(DevicePolicyManager::class.java).isAdminActive(AdminReceiver.component(activity))
        return booleanArrayOf(a11y, notifications, location, background, battery, admin, Alarms.canBeExact(activity))
    }

    /** Opens the system screen or permission dialog of onboarding step [key]. */
    @JvmStatic
    fun request(activity: Activity, key: String) = activity.runOnUiThread {
        Log.i(TAG, "onboarding request $key")
        try {
            open(activity, key)
        } catch (e: ActivityNotFoundException) {
            Log.e(TAG, "no screen for $key: $e")
            activity.startActivity(appInfo(activity))
        }
    }

    private fun appInfo(a: Activity) =
        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${a.packageName}"))

    private fun open(a: Activity, key: String) {
        val pkg = Uri.parse("package:${a.packageName}")
        val fine = Manifest.permission.ACCESS_FINE_LOCATION
        val coarse = Manifest.permission.ACCESS_COARSE_LOCATION
        when (key) {
            "accessibility" -> a.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
            "notifications" -> if (Build.VERSION.SDK_INT >= 33) {
                ask(a, key, Manifest.permission.POST_NOTIFICATIONS)
            } else {
                a.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, a.packageName))
            }
            "location" -> ask(a, key, fine, coarse)
            // Background is a second step: Android ignores it before the foreground grant, and on
            // 30+ it opens the app's location page ("Allow all the time").
            "background_location" -> when {
                !granted(a, coarse) -> ask(a, "location", fine, coarse)
                Build.VERSION.SDK_INT >= 29 -> ask(a, key, Manifest.permission.ACCESS_BACKGROUND_LOCATION)
            }
            "battery" -> a.startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkg))
            "device_admin" -> a.startActivity(
                Intent(DevicePolicyManager.ACTION_ADD_DEVICE_ADMIN)
                    .putExtra(DevicePolicyManager.EXTRA_DEVICE_ADMIN, AdminReceiver.component(a))
                    .putExtra(DevicePolicyManager.EXTRA_ADD_EXPLANATION, Native.onboardingText(key)),
            )
            "app_info" -> a.startActivity(appInfo(a))
            "exact_alarm" -> if (Build.VERSION.SDK_INT >= 31) {
                a.startActivity(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, pkg))
            }
            else -> Log.w(TAG, "unknown onboarding key $key")
        }
    }

    /** A permanently denied permission shows no dialog: from the second ask on, open App info. */
    private fun ask(a: Activity, key: String, vararg perms: String) {
        if (key in asked && perms.none { a.shouldShowRequestPermissionRationale(it) }) {
            a.startActivity(appInfo(a))
            return
        }
        asked += key
        a.requestPermissions(perms, PERMISSION_REQUEST)
    }
}
