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
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityWindowInfo
import androidx.core.content.ContextCompat

/**
 * The enforcer: on each foreground window change asks Rust whether the app is locked and, if
 * so, brings the lock screen (the NativeActivity) to the front. During a lock it also checks the
 * other windows on screen (picture-in-picture, split screen), except during a call. Reads no
 * screen content: only event package/class names and window type, mode and bounds, never a node.
 */
class LockService : AccessibilityService() {
    /** Last full-screen app; overlays (shade, system dialogs) and keyboards never replace it. */
    private var lastPkg: String? = null
    private var imes: Set<String> = emptySet()

    /** Window id -> package of the window-state event that showed it (no content read). */
    private val windowPkgs = HashMap<Int, String>()

    /** Window ids mapped by their own event: a splash-time guess never overwrites them. */
    private val ownMapped = HashSet<Int>()

    /** Window ids listed at the last check: a mapping is dropped once its window is gone. */
    private var listed: Set<Int> = emptySet()

    /** Window id -> PiP dismiss drags dispatched (capped at [PIP_MAX_DRAGS]). */
    private val pipDrags = HashMap<Int, Int>()
    private var pipDragging = false
    private val handler = Handler(Looper.getMainLooper())

    /** The lock screen was asked for and no window of ours has shown since. */
    private var lockPending = false

    /** Some OEMs (HyperOS/MIUI without its pop-up permission) drop the start silently. */
    private val lockNotShown = Runnable {
        if (!lockPending) return@Runnable
        lockPending = false
        val front = windows.firstOrNull { it.isActive && it.type == AccessibilityWindowInfo.TYPE_APPLICATION }
        if (front != null && windowPkgs[front.id] == packageName) return@Runnable
        performGlobalAction(GLOBAL_ACTION_HOME)
        Log.w(TAG, "lock: lock screen did not show -> HOME")
    }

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
        Tick.run(this) // notification: guard active again
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent) {
        when (event.eventType) {
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED -> onWindowState(event)
            AccessibilityEvent.TYPE_WINDOWS_CHANGED -> checkWindows()
        }
    }

    private fun onWindowState(event: AccessibilityEvent) {
        val pkg = event.packageName?.toString() ?: return
        val ws = windows
        if (event.windowId >= 0) {
            windowPkgs[event.windowId] = pkg
            ownMapped += event.windowId
        }
        // Typing in an allowed app must never be locked; the keyboard's own app still is. The
        // window type does not depend on the (possibly stale) list of enabled keyboards.
        val imeWindow = ws.any { it.id == event.windowId && it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }
        if (RuntimeAllow.isKeyboardWindow(pkg, event.className?.toString(), imes, imeWindow, ::isActivity)) return
        // A lock that starts while the shade is up judges the app underneath.
        if (pkg !in RuntimeAllow.overlays) {
            // The event's window is not on screen (a splash): the active app window is this app's.
            // Never over a window its own event named (an allowed app must not inherit a locked label).
            if (pkg != packageName && ws.none { it.id == event.windowId }) {
                ws.firstOrNull { it.isActive && it.type == AccessibilityWindowInfo.TYPE_APPLICATION }
                    ?.takeIf { it.id !in ownMapped }
                    ?.let { windowPkgs[it.id] = pkg }
            }
            lastPkg = pkg
        }
        // Our own window (lock screen, capture bridge) is in front: a later recheck() must not
        // re-judge the app that was in front before it, or it pulls the lock screen over the camera.
        if (pkg == packageName) {
            lockPending = false
            return
        }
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
     * system's dismiss target, split screen is closed, then the lock screen shown. Never during
     * a call, and never a PiP of an unknown app (it may be a WhatsApp call): those are left to
     * the lock screen. Never reads a window's content.
     */
    private fun checkWindows() {
        val ws = windows
        val ids = ws.mapTo(HashSet()) { it.id }
        // A window-state event can come before its window is listed: drop only windows gone.
        val gone = listed - ids
        listed = ids
        windowPkgs.keys.removeAll(gone)
        ownMapped.removeAll(gone)
        pipDrags.keys.removeAll(gone)
        // Ids never listed (splash windows) would pile up.
        if (windowPkgs.size > WINDOW_MAP_MAX) windowPkgs.keys.retainAll(ids)
        ownMapped.retainAll(windowPkgs.keys)
        val split = ws.any { it.type == AccessibilityWindowInfo.TYPE_SPLIT_SCREEN_DIVIDER }
        if (!split) splitClosing = false
        // A call (WhatsApp, Telepon) may own the PiP or the other split pane.
        if (RuntimeAllow.inCall(getSystemService(AudioManager::class.java).mode)) return
        for (w in ws) {
            if (w.type != AccessibilityWindowInfo.TYPE_APPLICATION) continue
            val pkg = windowPkgs[w.id]
            if (pkg == packageName) continue
            if (w.isInPictureInPictureMode) {
                if (pkg != null && Native.isAppLocked(pkg)) closePip(w, pkg)
                continue
            }
            // A pane no event named (e.g. its window opened before the guard connected) is
            // left alone: failing closed shut an allowed split (Telepon + Kontak) on the emulator.
            if (pkg == null || !split || !Native.isAppLocked(pkg)) continue
            if (!splitClosing) {
                splitClosing = performGlobalAction(GLOBAL_ACTION_TOGGLE_SPLIT_SCREEN)
                Log.i(TAG, "lock: ${shown(pkg)} in split screen -> split toggle ${if (splitClosing) "ok" else "refused"}")
            }
            // Debounced by state: the lock screen is already in front (each launch is a
            // windows change; relaunching on every one loops).
            if (lastPkg != packageName) showLockScreen(pkg)
            return
        }
    }

    /** Drags the PiP window onto the dismiss target at the bottom centre (as a finger would). */
    private fun closePip(w: AccessibilityWindowInfo, pkg: String) {
        // The drag itself moves the window (more window events); a new gesture would cancel it.
        if (pipDragging) return
        // A device whose PiP ignores the drag gets no endless gestures: the app is locked again
        // as soon as it leaves PiP.
        val drags = pipDrags.getOrDefault(w.id, 0)
        if (drags >= PIP_MAX_DRAGS) return
        pipDrags[w.id] = drags + 1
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
        Log.i(TAG, "lock: ${shown(pkg)} in pip -> dismiss drag ${drags + 1}/$PIP_MAX_DRAGS")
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
            lockPending = true
            handler.removeCallbacks(lockNotShown)
            handler.postDelayed(lockNotShown, LOCK_SHOWN_TIMEOUT_MS)
            Log.i(TAG, "lock: ${shown(pkg)} -> lock screen")
        } catch (e: Exception) {
            performGlobalAction(GLOBAL_ACTION_HOME)
            Log.w(TAG, "lock: ${shown(pkg)} -> HOME", e)
        }
    }

    /** Which app is in front is private: release logcat does not name it. */
    private fun shown(pkg: String) = if (BuildConfig.DEBUG) pkg else "app"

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
        Tick.run(this) // notification: "Penjaga kunci mati"
    }

    companion object {
        @Volatile
        var instance: LockService? = null

        private const val TAG = "PrayerKt"

        // Platform calibration, not a user tunable: a slow drag lets the PiP dismiss target
        // (bottom centre of the screen) catch the window before the finger lifts.
        private const val PIP_DRAG_MS = 1200L
        private const val PIP_DISMISS_Y = 0.92f
        private const val PIP_RETRY_MS = 1000L

        /** Platform calibration: our window shows well within this, else the start was dropped. */
        private const val LOCK_SHOWN_TIMEOUT_MS = 1000L

        /** Dismiss drags per PiP window; after that the lock screen alone covers the app. */
        private const val PIP_MAX_DRAGS = 3

        /** Bound on remembered window ids; far above the windows of one screen. */
        private const val WINDOW_MAP_MAX = 64
    }
}
