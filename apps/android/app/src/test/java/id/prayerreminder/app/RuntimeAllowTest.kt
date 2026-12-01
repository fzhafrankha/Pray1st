package id.prayerreminder.app

import org.junit.Assert.assertEquals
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

    @Test fun overlaysAreImesAndSystemUi() {
        assertEquals(setOf("ime", "com.android.systemui"), RuntimeAllow.overlays(listOf("ime")))
    }

    /** Ruling P5: the accessibility consent text is exact (unit tests run in the module dir). */
    @Test fun a11yDescriptionIsExact() {
        val xml = File("src/main/res/values/strings.xml").readText()
        assertTrue(xml.contains("<string name=\"a11y_desc\">Mengunci aplikasi yang kamu pilih saat " +
            "waktu sholat. Tidak membaca isi layar, ketikan, atau pesan.</string>"))
    }
}
