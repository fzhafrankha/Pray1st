package id.prayerreminder.app

/** Pure decisions behind [Locator], host-testable. */
object LocationPolicy {
    /** A fix counts as fresh when 0 <= age < [windowMs]; a negative age (bogus clock) is stale. */
    fun isFresh(ageMs: Long, windowMs: Long): Boolean = ageMs in 0 until windowMs

    /** The GPS one-shot runs only with FINE permission and when no fresh fix exists. */
    fun gpsFallbackNeeded(hasFine: Boolean, freshFixSeen: Boolean): Boolean = hasFine && !freshFixSeen
}
