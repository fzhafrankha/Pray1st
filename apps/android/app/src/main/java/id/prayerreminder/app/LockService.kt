package id.prayerreminder.app

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Path
import android.graphics.Rect
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityWindowInfo
import androidx.core.content.ContextCompat

/**
 * The enforcer: on each foreground window change asks Rust whether the app is locked and, if
 * so, brings the lock screen (the NativeActivity) to the front. During a lock it also checks the
 * other windows on screen (picture-in-picture, split screen). Reads no screen
 * content: only event package/class names and window type, mode and bounds, never a node.
 */
class LockService : AccessibilityService() {
    /** Last full-screen app; overlays (shade, system dialogs) and keyboards never replace it. */
    private var lastPkg: String? = null
    private var imes: Set<String> = emptySet()

    /** Window id -> package of the window-state event that showed it (no content read). */
    private val windowPkgs = HashMap<Int, String>()
    private var pipDragging = false
    private val handler = Handler(Looper.getMainLooper())

    /** Split screen already toggled off once: toggling again while it closes would reopen it. */
    private var splitClosing = false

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
        when (event.eventType) {
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED -> onWindowState(event)
            AccessibilityEvent.TYPE_WINDOWS_CHANGED -> checkWindows()
        }
    }

    private fun onWindowState(event: AccessibilityEvent) {
        val pkg = event.packageName?.toString() ?: return
        if (event.windowId >= 0) windowPkgs[event.windowId] = pkg
        // Our own window (lock screen, capture bridge) is in front: a later recheck() must not
        // re-judge the app that was in front before it, or it pulls the lock screen over the camera.
        if (pkg == packageName) {
            lastPkg = pkg
            return
        }
        // Typing in an allowed app must never be locked; the keyboard's own app still is.
        if (RuntimeAllow.isKeyboardWindow(pkg, event.className?.toString(), imes, ::isActivity)) return
        // A lock that starts while the shade is up judges the app underneath.
        if (pkg !in RuntimeAllow.overlays) lastPkg = pkg
        judge(pkg)
    }

    private fun isActivity(pkg: String, cls: String): Boolean = try {
        packageManager.getActivityInfo(ComponentName(pkg, cls), 0)
        true
    } catch (e: PackageManager.NameNotFoundException) {
        false
    }

    /** Re-judges the last app, e.g. when a lock window starts while it stays in front. */
    fun recheck() {
        lastPkg?.let { judge(it) }
        checkWindows()
    }

    /**
     * Locked apps in windows beside the one in front: picture-in-picture is dragged onto the
     * system's dismiss target, split screen is closed, then the lock screen shown. Never reads a
     * window's content.
     */
    private fun checkWindows() {
        val ws = windows
        windowPkgs.keys.retainAll(ws.mapTo(HashSet()) { it.id })
        // A window-state event may carry the id of a splash window: an app window we have no
        // package for yet belongs to the app last in front once it is the active one. (A guess:
        // used for PiP and split screen only, never to lock the window in front.)
        ws.firstOrNull { it.isActive && it.type == AccessibilityWindowInfo.TYPE_APPLICATION && it.id !in windowPkgs }
            ?.let { w -> lastPkg?.let { windowPkgs[w.id] = it } }
        val split = ws.any { it.type == AccessibilityWindowInfo.TYPE_SPLIT_SCREEN_DIVIDER }
        if (!split) splitClosing = false
        for (w in ws) {
            if (w.type != AccessibilityWindowInfo.TYPE_APPLICATION) continue
            val pkg = windowPkgs[w.id]
            if (pkg == packageName) continue
            if (w.isInPictureInPictureMode) {
                // A PiP we never saw open (service connected later) counts as a not-allowed app.
                if (Native.isAppLocked(pkg ?: UNKNOWN_PKG)) closePip(w, pkg)
                continue
            }
            if (pkg == null || !split || !Native.isAppLocked(pkg)) continue
            if (!splitClosing) {
                splitClosing = performGlobalAction(GLOBAL_ACTION_TOGGLE_SPLIT_SCREEN)
                Log.i(TAG, "lock: $pkg in split screen -> split closed")
            }
            showLockScreen(pkg)
            return
        }
    }

    /** Drags the PiP window onto the dismiss target at the bottom centre (as a finger would). */
    private fun closePip(w: AccessibilityWindowInfo, pkg: String?) {
        // The drag itself moves the window (more window events); a new gesture would cancel it.
        if (pipDragging) return
        pipDragging = true
        val from = Rect().also { w.getBoundsInScreen(it) }
        val screen = resources.displayMetrics
        val path = Path().apply {
            moveTo(from.exactCenterX(), from.exactCenterY())
            lineTo(screen.widthPixels / 2f, screen.heightPixels * PIP_DISMISS_Y)
        }
        val drag = GestureDescription.StrokeDescription(path, 0, PIP_DRAG_MS)
        val done = object : GestureResultCallback() {
            // Look again once the window settled: a drag made while the PiP was still
            // animating in (or cancelled by the lock screen opening) is retried. Not at once:
            // a new drag would grab the window off the dismiss target.
            override fun onCompleted(g: GestureDescription) = retryLater()
            override fun onCancelled(g: GestureDescription) = retryLater()
        }
        pipDragging = dispatchGesture(GestureDescription.Builder().addStroke(drag).build(), done, null)
        Log.i(TAG, "lock: ${pkg ?: "?"} in pip -> dismiss drag")
    }

    private fun retryLater() {
        pipDragging = false
        handler.postDelayed(::checkWindows, PIP_RETRY_MS)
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
        imes = RuntimeAllow.imes(this)
    }

    private fun showLockScreen(pkg: String) {
        try {
            startActivity(
                Intent().setClassName(packageName, "android.app.NativeActivity")
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT),
            )
            // Our window is in front now, even when no event says so (a reorder) or the locked
            // app's own event arrives late: a later recheck() must not pull it over the camera.
            lastPkg = packageName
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
        handler.removeCallbacksAndMessages(null)
        runCatching { unregisterReceiver(packagesChanged) }
        PrayerService.start(this) // notification: "Penjaga kunci mati"
    }

    companion object {
        @Volatile
        var instance: LockService? = null

        private const val TAG = "PrayerKt"

        /** Not an installed package: judged like an app the user did not allow. */
        private const val UNKNOWN_PKG = ""

        // Platform calibration, not a user tunable: a slow drag lets the PiP dismiss target
        // (bottom centre of the screen) catch the window before the finger lifts.
        private const val PIP_DRAG_MS = 1200L
        private const val PIP_DISMISS_Y = 0.92f
        private const val PIP_RETRY_MS = 1000L
    }
}
