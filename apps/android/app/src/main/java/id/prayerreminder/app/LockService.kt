package id.prayerreminder.app

import android.accessibilityservice.AccessibilityService
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.util.Log
import android.view.accessibility.AccessibilityEvent
import androidx.core.content.ContextCompat

/**
 * The enforcer: on each foreground window change asks Rust whether the app is locked and, if
 * so, brings the lock screen (the NativeActivity) to the front. Reads no screen content.
 */
class LockService : AccessibilityService() {
    /** Last full-screen app; overlays (keyboard, shade, system dialogs) never replace it. */
    private var lastPkg: String? = null
    private var overlays: Set<String> = emptySet()

    /** Launchers/keyboards installed, removed or switched: the allow-list must follow. */
    private val packagesChanged = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            Log.i(TAG, "runtime refresh: ${intent.action}")
            refresh()
        }
    }

    override fun onServiceConnected() {
        instance = this
        refresh()
        val pkgs = IntentFilter().apply {
            addAction(Intent.ACTION_PACKAGE_ADDED)
            addAction(Intent.ACTION_PACKAGE_REPLACED)
            addAction(Intent.ACTION_PACKAGE_REMOVED)
            addDataScheme("package")
        }
        // System broadcasts still reach a not-exported receiver.
        val flags = ContextCompat.RECEIVER_NOT_EXPORTED
        ContextCompat.registerReceiver(this, packagesChanged, pkgs, flags)
        ContextCompat.registerReceiver(this, packagesChanged, IntentFilter(Intent.ACTION_INPUT_METHOD_CHANGED), flags)
        Log.i(TAG, "guard connected")
        PrayerService.start(this) // notification: guard active again
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent) {
        if (event.eventType != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) return
        val pkg = event.packageName?.toString() ?: return
        // Our own window (lock screen, capture bridge) is in front: a later recheck() must not
        // re-judge the app that was in front before it, or it pulls the lock screen over the camera.
        if (pkg == packageName) {
            lastPkg = pkg
            return
        }
        // A lock that starts while the shade/keyboard is up judges the app underneath.
        if (pkg !in overlays) lastPkg = pkg
        judge(pkg)
    }

    /** Re-judges the last app, e.g. when a lock window starts while it stays in front. */
    fun recheck() {
        lastPkg?.let { judge(it) }
    }

    private fun judge(pkg: String) {
        val locked = RuntimeAllow.lockedAfterRefresh(pkg, Native::isAppLocked) {
            Log.i(TAG, "runtime refresh")
            refresh()
        }
        if (locked) showLockScreen(pkg)
    }

    private fun refresh() {
        RuntimeAllow.push(this)
        overlays = RuntimeAllow.overlays(RuntimeAllow.imes(this))
    }

    private fun showLockScreen(pkg: String) {
        try {
            startActivity(
                Intent().setClassName(packageName, "android.app.NativeActivity")
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT),
            )
            Log.i(TAG, "lock: $pkg -> lock screen")
        } catch (e: Exception) {
            performGlobalAction(GLOBAL_ACTION_HOME)
            Log.w(TAG, "lock: $pkg -> HOME", e)
        }
    }

    override fun onInterrupt() {}

    override fun onUnbind(intent: Intent?): Boolean {
        stop()
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        stop()
        super.onDestroy()
    }

    /** Idempotent: onUnbind and onDestroy both run on a normal shutdown. */
    private fun stop() {
        if (instance !== this) return
        instance = null
        runCatching { unregisterReceiver(packagesChanged) }
        PrayerService.start(this) // notification: "Penjaga kunci mati"
    }

    companion object {
        @Volatile
        var instance: LockService? = null
        private const val TAG = "PrayerKt"
    }
}
