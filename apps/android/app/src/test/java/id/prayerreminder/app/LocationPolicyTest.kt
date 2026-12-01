package id.prayerreminder.app

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LocationPolicyTest {
    @Test fun freshWithinWindowOnly() {
        assertTrue(LocationPolicy.isFresh(0, 90_000))
        assertTrue(LocationPolicy.isFresh(89_999, 90_000))
        assertFalse(LocationPolicy.isFresh(90_000, 90_000))
    }

    @Test fun negativeAgeIsStale() = assertFalse(LocationPolicy.isFresh(-1, 90_000))

    @Test fun fallbackNeedsFineAndNoFreshFix() {
        assertTrue(LocationPolicy.gpsFallbackNeeded(hasFine = true, freshFixSeen = false))
        assertFalse(LocationPolicy.gpsFallbackNeeded(hasFine = true, freshFixSeen = true))
        assertFalse(LocationPolicy.gpsFallbackNeeded(hasFine = false, freshFixSeen = false))
    }
}
