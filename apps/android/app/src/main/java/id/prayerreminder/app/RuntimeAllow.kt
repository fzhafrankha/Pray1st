package id.prayerreminder.app

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioManager
import android.provider.ContactsContract
import android.provider.MediaStore
import android.telecom.TelecomManager
import android.view.inputmethod.InputMethodManager

/**
 * Device-specific packages that must never be locked (launchers, SystemUI, the power menu, the
 * default dialer and contacts apps) and the camera apps allowed during a photo capture. Pushed
 * to the Engine at runtime because their names differ per device. Keyboards are not on the
 * list: their owner package can be a full app (Google voice typing is the Google app), so only
 * their keyboard windows are spared ([isKeyboardWindow]).
 */
object RuntimeAllow {
    private const val SYSTEM_UI = "com.android.systemui"

    /** Package of the power menu and other system dialogs. */
    private const val SYSTEM_DIALOGS = "android"

    /** Window class of a soft keyboard (InputMethodService). */
    private const val SOFT_INPUT_WINDOW = "android.inputmethodservice.SoftInputWindow"

    fun allowList(ownPkg: String, homePkgs: List<String>, phonePkgs: List<String>): Array<String> =
        (listOf(ownPkg, SYSTEM_UI, SYSTEM_DIALOGS) + homePkgs + phonePkgs).distinct().toTypedArray()

    /** Windows drawn over the app underneath (shade, chooser, system dialogs). */
    val overlays: Set<String> = setOf(SYSTEM_UI, SYSTEM_DIALOGS)

    /**
     * A keyboard's own window (an input-method window, or not an Activity of a keyboard
     * package): never judged, never replaces the app underneath, so typing in an allowed app is
     * never locked. Activities of a keyboard package (the Google app, keyboard settings) are
     * judged like any app. [imeWindow] and the window class do not need [imes] to be current.
     */
    fun isKeyboardWindow(
        pkg: String, cls: String?, imes: Set<String>, imeWindow: Boolean, isActivity: (String, String) -> Boolean,
    ): Boolean =
        imeWindow || cls == SOFT_INPUT_WINDOW || (pkg in imes && (cls == null || !isActivity(pkg, cls)))

    /** [AudioManager.getMode] of a phone or VoIP (WhatsApp) call: its windows are left alone. */
    fun inCall(audioMode: Int): Boolean =
        audioMode == AudioManager.MODE_IN_CALL || audioMode == AudioManager.MODE_IN_COMMUNICATION

    /**
     * A locked verdict may come from a stale list (a launcher or keyboard added since the last
     * push), so [refresh] once and ask again: an allowed app must never be locked.
     */
    fun lockedAfterRefresh(pkg: String, isLocked: (String) -> Boolean, refresh: () -> Unit): Boolean {
        if (!isLocked(pkg)) return false
        refresh()
        return isLocked(pkg)
    }

    fun imes(ctx: Context): Set<String> =
        ctx.getSystemService(InputMethodManager::class.java).enabledInputMethodList.map { it.packageName }.toSet()

    /** Default dialer plus every dialer and contacts app (emergency calls must stay reachable). */
    fun phoneApps(ctx: Context): List<String> =
        listOfNotNull(ctx.getSystemService(TelecomManager::class.java)?.defaultDialerPackage) +
            packagesFor(ctx, Intent(Intent.ACTION_DIAL)) +
            packagesFor(ctx, Intent(Intent.ACTION_VIEW, ContactsContract.Contacts.CONTENT_URI))

    /**
     * Real launchers from HOME resolvers `(package, priority)`: Settings' FallbackHome answers
     * HOME with a negative priority (-1000) and must not make Settings allowed. The default
     * HOME ([current], `resolveActivity`) is always added unless it is FallbackHome, and with no
     * real launcher left every resolver counts: the user is never left without a Home.
     */
    fun launchers(homes: List<Pair<String, Int>>, current: Pair<String, Int>? = null): List<String> {
        val real = homes.filter { it.second >= 0 }.ifEmpty { homes }.map { it.first }
        return (real + listOfNotNull(current?.takeIf { it.second >= 0 }?.first)).distinct()
    }

    fun collect(ctx: Context): Array<String> {
        val home = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
        val pm = ctx.packageManager
        val homes = pm.queryIntentActivities(home, 0).map { it.activityInfo.packageName to it.priority }
        val current = pm.resolveActivity(home, PackageManager.MATCH_DEFAULT_ONLY)?.let { it.activityInfo.packageName to it.priority }
        return allowList(ctx.packageName, launchers(homes, current), phoneApps(ctx))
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
