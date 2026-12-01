package id.prayerreminder.app

import android.accessibilityservice.AccessibilityService
import android.content.Intent
import android.util.Log
import android.view.accessibility.AccessibilityEvent

/**
 * The enforcer: on each foreground window change asks Rust whether the app is locked and, if
 * so, brings the lock screen (the NativeActivity) to the front. Reads no screen content.
 */
class LockService : AccessibilityService() {
    /** Last full-screen app; overlays (keyboard, shade) never replace it. */
    private var lastPkg: String? = null
    private var overlays: Set<String> = emptySet()

    override fun onServiceConnected() {
        instance = this
        RuntimeAllow.push(this)
        overlays = RuntimeAllow.overlays(RuntimeAllow.imes(this))
        Log.i(TAG, "guard connected")
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent) {
        if (event.eventType != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) return
        val pkg = event.packageName?.toString() ?: return
        if (pkg == packageName) return
        // A lock that starts while the shade/keyboard is up judges the app underneath.
        if (pkg !in overlays) lastPkg = pkg
        if (Native.isAppLocked(pkg)) showLockScreen(pkg)
    }

    /** Re-judges the last app, e.g. when a lock window starts while it stays in front. */
    fun recheck() {
        lastPkg?.let { if (Native.isAppLocked(it)) showLockScreen(it) }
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
        instance = null
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        instance = null
        super.onDestroy()
    }

    companion object {
        @Volatile
        var instance: LockService? = null
        private const val TAG = "PrayerKt"
    }
}
