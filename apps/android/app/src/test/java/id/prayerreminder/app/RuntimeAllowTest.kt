package id.prayerreminder.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class RuntimeAllowTest {
    @Test fun allowListHasSelfSystemUiPowerMenuLaunchersAndPhoneApps() {
        val l = RuntimeAllow.allowList("id.prayerreminder.app",
            listOf("com.google.android.apps.nexuslauncher", "com.android.settings"),
            listOf("com.oem.dialer", "com.oem.contacts"))
        assertTrue(l.toList().containsAll(listOf("id.prayerreminder.app", "com.android.systemui", "android",
            "com.google.android.apps.nexuslauncher", "com.oem.dialer", "com.oem.contacts")))
    }

    // Device fix D2: Settings' FallbackHome (priority -1000) answers HOME on AOSP; it is no launcher.
    @Test fun fallbackHomeIsNoLauncher() {
        val homes = listOf("com.miui.home" to 0, "com.android.settings" to -1000, "com.oem.launcher" to 10)
        assertEquals(listOf("com.miui.home", "com.oem.launcher"), RuntimeAllow.launchers(homes))
    }

    // Device-fix review I1: the default HOME is always allowed (unless FallbackHome), and with no
    // real launcher left every HOME resolver is: the user is never trapped without a Home.
    @Test fun defaultHomeAlwaysAllowedAndNeverEmpty() {
        val homes = listOf("com.miui.home" to 0, "com.android.settings" to -1000)
        assertEquals(listOf("com.miui.home", "com.oem.default"),
            RuntimeAllow.launchers(homes, "com.oem.default" to 0))
        assertEquals(listOf("com.miui.home"), RuntimeAllow.launchers(homes, "com.android.settings" to -1000))
        assertEquals(listOf("com.android.settings"), RuntimeAllow.launchers(listOf("com.android.settings" to -1000)))
        assertEquals(listOf("com.android.settings"),
            RuntimeAllow.launchers(listOf("com.android.settings" to -1000), "com.android.settings" to -1000))
    }

    // Device-fix review m2: only IGNORED/ERRORED is denied; MODE_DEFAULT (no MIUI op) is unknown.
    @Test fun popupOpModes() {
        assertEquals(true, Shell.popupAllowed(android.app.AppOpsManager.MODE_ALLOWED))
        assertEquals(false, Shell.popupAllowed(android.app.AppOpsManager.MODE_IGNORED))
        assertEquals(false, Shell.popupAllowed(android.app.AppOpsManager.MODE_ERRORED))
        assertEquals(null, Shell.popupAllowed(android.app.AppOpsManager.MODE_DEFAULT))
    }

    @Test fun allowListHasNoDuplicates() {
        val l = RuntimeAllow.allowList("p", listOf("x", "x"), listOf("x"))
        assertEquals(l.size, l.toSet().size)
    }

    // Ruling T4c: system dialogs/chooser ("android") are overlays too. Keyboards are filtered
    // before (isKeyboardWindow), so they are no overlay (final review: T4a superseded).
    @Test fun overlaysAreSystemUiAndSystemDialogs() {
        assertEquals(setOf("com.android.systemui", "android"), RuntimeAllow.overlays)
    }

    // Final review: the Google voice-typing IME is owned by the Google app; only its keyboard
    // windows are spared, its activities (search, in-app browser) are judged.
    private val google = "com.google.android.googlequicksearchbox"
    private val imes = setOf(google, "com.google.android.inputmethod.latin")
    private val activities = setOf("$google/com.google.android.apps.search.googleapp.activity.GoogleAppActivity")
    private val isActivity = { pkg: String, cls: String -> "$pkg/$cls" in activities }

    @Test fun keyboardWindowsOfImePackagesAreSpared() {
        assertTrue(RuntimeAllow.isKeyboardWindow(google, "android.inputmethodservice.SoftInputWindow", imes, false, isActivity))
        assertTrue(RuntimeAllow.isKeyboardWindow("com.google.android.inputmethod.latin", "android.widget.FrameLayout", imes, false, isActivity))
        assertTrue(RuntimeAllow.isKeyboardWindow(google, null, imes, false, isActivity))
    }

    @Test fun activitiesOfImePackagesAreJudged() {
        assertFalse(RuntimeAllow.isKeyboardWindow(google,
            "com.google.android.apps.search.googleapp.activity.GoogleAppActivity", imes, false, isActivity))
    }

    @Test fun nonImePackagesAreNeverKeyboardWindows() {
        assertFalse(RuntimeAllow.isKeyboardWindow("com.android.chrome", null, imes, false, isActivity))
    }

    // Follow-up B3: a keyboard enabled since the last refresh (stale imes) is still a keyboard.
    @Test fun keyboardWindowsNeedNoCurrentImeList() {
        val stale = emptySet<String>()
        assertTrue(RuntimeAllow.isKeyboardWindow("new.keyboard", "android.inputmethodservice.SoftInputWindow", stale, false, isActivity))
        assertTrue(RuntimeAllow.isKeyboardWindow("new.keyboard", "android.widget.FrameLayout", stale, true, isActivity))
        assertFalse(RuntimeAllow.isKeyboardWindow("new.keyboard", "android.widget.FrameLayout", stale, false, isActivity))
    }

    // Follow-up B1: phone and VoIP (WhatsApp) calls leave PiP and split windows alone.
    @Test fun callModesAreCalls() {
        assertTrue(RuntimeAllow.inCall(android.media.AudioManager.MODE_IN_CALL))
        assertTrue(RuntimeAllow.inCall(android.media.AudioManager.MODE_IN_COMMUNICATION))
        assertFalse(RuntimeAllow.inCall(android.media.AudioManager.MODE_NORMAL))
        assertFalse(RuntimeAllow.inCall(android.media.AudioManager.MODE_RINGTONE))
    }

    // Ruling T4b: a "locked" verdict may come from a stale allow-list; refresh once and re-ask.
    @Test fun lockedVerdictIsRecheckedAfterOneRefresh() {
        var allowed = false
        var refreshes = 0
        val locked = RuntimeAllow.lockedAfterRefresh("new.launcher", { !allowed }, { refreshes++; allowed = true })
        assertFalse(locked)
        assertEquals(1, refreshes)
    }

    @Test fun stillLockedAfterRefreshStaysLocked() {
        var refreshes = 0
        assertTrue(RuntimeAllow.lockedAfterRefresh("com.android.chrome", { true }, { refreshes++ }))
        assertEquals(1, refreshes)
    }

    @Test fun freeVerdictNeedsNoRefresh() {
        var refreshes = 0
        assertFalse(RuntimeAllow.lockedAfterRefresh("com.android.dialer", { false }, { refreshes++ }))
        assertEquals(0, refreshes)
    }

    /** Ruling P5: the accessibility consent text is exact (unit tests run in the module dir). */
    @Test fun a11yDescriptionIsExact() {
        val en = File("src/main/res/values/strings.xml").readText()
        assertTrue(en.contains("<string name=\"a11y_desc\">Locks the apps you choose at prayer time. " +
            "Sees which app and window is on screen, and can close floating windows of a locked app. " +
            "Does not read screen content, typing or messages. Accessibility data is sent nowhere.</string>"))
        val xml = File("src/main/res/values-in/strings.xml").readText()
        assertTrue(xml.contains("<string name=\"a11y_desc\">Mengunci aplikasi yang kamu pilih saat " +
            "waktu sholat. Melihat aplikasi dan jendela mana yang tampil di layar, dan bisa menutup " +
            "jendela mengambang aplikasi yang terkunci. Tidak membaca isi layar, ketikan, atau pesan. " +
            "Data aksesibilitas tidak dikirim ke mana pun.</string>"))
    }
}
