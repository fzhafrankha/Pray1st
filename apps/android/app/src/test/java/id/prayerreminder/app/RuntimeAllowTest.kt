package id.prayerreminder.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class RuntimeAllowTest {
    @Test fun allowListHasSelfSystemUiPowerMenuLaunchersAndImes() {
        val l = RuntimeAllow.allowList("id.prayerreminder.app",
            listOf("com.google.android.apps.nexuslauncher", "com.android.settings"),
            listOf("com.google.android.inputmethod.latin"))
        assertTrue(l.toList().containsAll(listOf("id.prayerreminder.app", "com.android.systemui", "android",
            "com.google.android.apps.nexuslauncher", "com.google.android.inputmethod.latin")))
    }

    @Test fun allowListHasNoDuplicates() {
        val l = RuntimeAllow.allowList("p", listOf("x", "x"), listOf("x"))
        assertEquals(l.size, l.toSet().size)
    }

    // Ruling T4c: system dialogs/chooser ("android") are overlays too.
    @Test fun overlaysAreImesSystemUiAndSystemDialogs() {
        assertEquals(setOf("ime", "com.android.systemui", "android"), RuntimeAllow.overlays(listOf("ime")))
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
        val xml = File("src/main/res/values/strings.xml").readText()
        assertTrue(xml.contains("<string name=\"a11y_desc\">Mengunci aplikasi yang kamu pilih saat " +
            "waktu sholat. Tidak membaca isi layar, ketikan, atau pesan.</string>"))
    }
}
