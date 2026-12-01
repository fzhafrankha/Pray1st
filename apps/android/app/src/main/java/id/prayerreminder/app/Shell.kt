package id.prayerreminder.app

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.app.AppOpsManager
import android.app.NotificationManager
import android.app.admin.DevicePolicyManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.os.Process
import android.provider.Settings
import android.text.format.DateFormat
import android.util.Log
import java.util.Locale

/** Static entry points the Rust UI (android_main thread) calls via JNI. */
object Shell {
    private const val TAG = "PrayerKt"
    private const val PERMISSION_REQUEST = 1

    /** MIUI `OP_BACKGROUND_START_ACTIVITY` (platform constant of HyperOS/MIUI). */
    private const val MIUI_OP_BACKGROUND_START = 10021
    private const val MIUI_PERM_EDITOR = "miui.intent.action.APP_PERM_EDITOR"
    private const val MIUI_SECURITY_CENTER = "com.miui.securitycenter"
    private val MIUI_PERM_EDITORS = listOf(
        "com.miui.permcenter.permissions.PermissionsEditorActivity",
        "com.miui.permcenter.permissions.AppPermissionsEditorActivity",
    )

    /** Onboarding keys whose runtime-permission dialog was already shown in this process. */
    private val asked = mutableSetOf<String>()

    /** The first-run pop-up on screen (main thread only). */
    private var prompt: AlertDialog? = null

    /** Language and clock format follow the device (Rust formats every text and time). */
    fun pushDevice(ctx: Context) = Native.setDevice(Locale.getDefault().language, DateFormat.is24HourFormat(ctx))

    /** The Rust UI tick: the user may have changed the 12/24-hour setting meanwhile. */
    @JvmStatic
    fun syncDevice(activity: Activity) = pushDevice(activity)

    private const val ANSWER_LATER = 0
    private const val ANSWER_CONTINUE = 1
    private const val ANSWER_APP_INFO = 2

    /**
     * First-run pop-up of onboarding step [key], texts from the Rust catalog. "Continue" opens
     * the step's page right away; every answer goes back to Rust ([Native.promptAnswer]).
     * [extra] (accessibility: "App info") is a third button on Android 13+, where restricted
     * settings can grey out the switch of a sideloaded app; the pop-up is asked again after it.
     */
    @JvmStatic
    fun prompt(activity: Activity, key: String, title: String, body: String, ok: String, later: String, extra: String) =
        activity.runOnUiThread {
            prompt?.dismiss()
            // Follow the system dark mode (NativeActivity's own theme does not), so the
            // values-night action colour lands on a dark dialog.
            val night = (activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
                Configuration.UI_MODE_NIGHT_YES
            val theme = if (night) android.R.style.Theme_DeviceDefault_Dialog_Alert
            else android.R.style.Theme_DeviceDefault_Light_Dialog_Alert
            prompt = AlertDialog.Builder(activity, theme)
                .setTitle(title)
                .setMessage(body)
                .setPositiveButton(ok) { _, _ ->
                    Native.promptAnswer(ANSWER_CONTINUE)
                    request(activity, key)
                }
                .setNegativeButton(later) { _, _ -> Native.promptAnswer(ANSWER_LATER) }
                .apply {
                    if (extra.isNotEmpty() && Build.VERSION.SDK_INT >= 33) {
                        setNeutralButton(extra) { _, _ ->
                            Native.promptAnswer(ANSWER_APP_INFO)
                            request(activity, "app_info")
                        }
                    }
                }
                // Back = later.
                .setOnCancelListener { Native.promptAnswer(ANSWER_LATER) }
                .show()
                .apply {
                    setCanceledOnTouchOutside(false)
                    // Button text in the app's action colour (token `primary`, res/values*/colors.xml).
                    val action = activity.getColor(R.color.action)
                    for (b in listOf(AlertDialog.BUTTON_POSITIVE, AlertDialog.BUTTON_NEGATIVE, AlertDialog.BUTTON_NEUTRAL)) {
                        getButton(b)?.setTextColor(action)
                    }
                }
        }

    /** A lock started: the lock screen is never hidden behind a pop-up (no answer is sent). */
    @JvmStatic
    fun dismissPrompt(activity: Activity) = activity.runOnUiThread {
        prompt?.dismiss()
        prompt = null
    }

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
    fun tick(activity: Activity) = Tick.run(activity)

    private fun granted(ctx: Context, perm: String) =
        ctx.checkSelfPermission(perm) == PackageManager.PERMISSION_GRANTED

    /**
     * Onboarding state, in `onboarding.rs` order: accessibility, notifications, location,
     * background location, battery, device admin, exact alarms allowed, then the Xiaomi pop-up
     * op: Xiaomi device, op readable, op allowed.
     */
    @JvmStatic
    fun permissionState(activity: Activity): BooleanArray {
        val lock = ComponentName(activity, LockService::class.java)
        // Stored as `pkg/.Short` or `pkg/full.Name`: compare parsed component names. Only the
        // switch counts: right after an app update the service is still rebinding, and asking
        // then would be a false prompt. A switched-on guard that is not running (crash) is shown
        // by the notification ("Penjaga kunci mati"), which reads LockService.instance.
        val a11y = Settings.Secure.getString(activity.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES)
            .orEmpty().split(':').any { ComponentName.unflattenFromString(it) == lock }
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
        val xiaomi = isXiaomi()
        val popup = if (xiaomi) backgroundPopup(activity) else null
        return booleanArrayOf(
            a11y, notifications, location, background, battery, admin, Alarms.canBeExact(activity),
            xiaomi, popup != null, popup == true,
        )
    }

    /** Xiaomi, Redmi and POCO report manufacturer "Xiaomi"; MIUI/HyperOS also set these props. */
    private fun isXiaomi() = Build.MANUFACTURER.equals("Xiaomi", ignoreCase = true) ||
        sysprop("ro.miui.ui.version.name").isNotEmpty() || sysprop("ro.mi.os.version.name").isNotEmpty()

    /** Hidden `SystemProperties.get`; "" when unreadable. */
    private fun sysprop(name: String): String = try {
        Class.forName("android.os.SystemProperties").getMethod("get", String::class.java).invoke(null, name) as? String ?: ""
    } catch (e: Exception) {
        ""
    }

    /**
     * Pop-up op mode -> allowed (true), denied (false) or unknown (null). MODE_DEFAULT (e.g. a
     * ROM without the MIUI op) is unknown: it must not raise a banner the user cannot clear.
     */
    fun popupAllowed(mode: Int): Boolean? = when (mode) {
        AppOpsManager.MODE_ALLOWED -> true
        AppOpsManager.MODE_IGNORED, AppOpsManager.MODE_ERRORED -> false
        else -> null
    }

    /**
     * HyperOS/MIUI op "show pop-up windows while running in the background": without it the
     * lock screen cannot start from the background. Hidden API: null when it cannot be read.
     */
    private fun backgroundPopup(ctx: Context): Boolean? = try {
        val check = AppOpsManager::class.java.getMethod(
            "checkOpNoThrow", Int::class.javaPrimitiveType, Int::class.javaPrimitiveType, String::class.java,
        )
        val mode = check.invoke(ctx.getSystemService(AppOpsManager::class.java), MIUI_OP_BACKGROUND_START, Process.myUid(), ctx.packageName)
        popupAllowed(mode as Int)
    } catch (e: Exception) {
        Log.w(TAG, "MIUI pop-up op unreadable: $e")
        null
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
                    .putExtra(DevicePolicyManager.EXTRA_ADD_EXPLANATION, Native.text(key)),
            )
            "app_info" -> a.startActivity(appInfo(a))
            "xiaomi_popup" -> openMiuiPermissions(a)
            "exact_alarm" -> if (Build.VERSION.SDK_INT >= 31) {
                a.startActivity(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, pkg))
            }
            else -> Log.w(TAG, "unknown onboarding key $key")
        }
    }

    /** The app's page in the HyperOS/MIUI permission editor ("Other permissions"), else App info. */
    private fun openMiuiPermissions(a: Activity) {
        for (cls in MIUI_PERM_EDITORS) {
            try {
                a.startActivity(
                    Intent(MIUI_PERM_EDITOR).setClassName(MIUI_SECURITY_CENTER, cls).putExtra("extra_pkgname", a.packageName),
                )
                return
            } catch (e: Exception) { // missing on this MIUI version, or not exported
                Log.w(TAG, "no MIUI editor $cls: $e")
            }
        }
        a.startActivity(appInfo(a))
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
