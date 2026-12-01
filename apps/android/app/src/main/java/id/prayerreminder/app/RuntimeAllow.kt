package id.prayerreminder.app

import android.content.Context
import android.content.Intent
import android.provider.MediaStore
import android.view.inputmethod.InputMethodManager

/**
 * Device-specific packages that must never be locked (launchers, keyboards, SystemUI, the
 * power menu) and the camera apps allowed during a photo capture. Pushed to the Engine at
 * runtime because their names differ per device.
 */
object RuntimeAllow {
    private const val SYSTEM_UI = "com.android.systemui"

    /** Package of the power menu and other system dialogs. */
    private const val SYSTEM_DIALOGS = "android"

    fun allowList(ownPkg: String, homePkgs: List<String>, imePkgs: List<String>): Array<String> =
        (listOf(ownPkg, SYSTEM_UI, SYSTEM_DIALOGS) + homePkgs + imePkgs).distinct().toTypedArray()

    /** Windows drawn over the app underneath (keyboard, shade, chooser, system dialogs). */
    fun overlays(imePkgs: List<String>): Set<String> = imePkgs.toSet() + SYSTEM_UI + SYSTEM_DIALOGS

    /**
     * A locked verdict may come from a stale list (a launcher or keyboard added since the last
     * push), so [refresh] once and ask again: an allowed app must never be locked.
     */
    fun lockedAfterRefresh(pkg: String, isLocked: (String) -> Boolean, refresh: () -> Unit): Boolean {
        if (!isLocked(pkg)) return false
        refresh()
        return isLocked(pkg)
    }

    fun imes(ctx: Context): List<String> =
        ctx.getSystemService(InputMethodManager::class.java).enabledInputMethodList.map { it.packageName }

    /** Every launcher, including Settings' FallbackHome (still locked: never_allowed in core). */
    fun collect(ctx: Context): Array<String> {
        val home = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
        return allowList(ctx.packageName, packagesFor(ctx, home), imes(ctx))
    }

    fun cameras(ctx: Context): Array<String> =
        packagesFor(ctx, Intent(MediaStore.ACTION_IMAGE_CAPTURE)).distinct().toTypedArray()

    fun push(ctx: Context) {
        Native.setRuntimeAllowed(collect(ctx))
        Native.setRuntimeCameraApps(cameras(ctx))
    }

    private fun packagesFor(ctx: Context, intent: Intent): List<String> =
        ctx.packageManager.queryIntentActivities(intent, 0).map { it.activityInfo.packageName }
}
