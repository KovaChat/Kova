package dev.alessiodam.kova.settings

import dev.alessiodam.kova.core.EmailAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SettingsRowsTest {
    @Test
    fun theAddressThatIsOnComesBeforeTheChosenOne() {
        val off = listOf(EmailAddress("a@x.org", false), EmailAddress("b@x.org", false))
        assertNull(emailShown(emptyList(), null))
        assertEquals("a@x.org", emailShown(off, null)?.address)
        assertEquals("b@x.org", emailShown(off, "b@x.org")?.address)
        val on = listOf(EmailAddress("a@x.org", true), EmailAddress("b@x.org", false))
        assertEquals("a@x.org", emailShown(on, "b@x.org")?.address)
    }

    @Test
    fun theTimeLeftCountsInMinutesAndSeconds() {
        assertEquals("Works once, for 2:05 more.", timeLeft(125_999))
    }
}
