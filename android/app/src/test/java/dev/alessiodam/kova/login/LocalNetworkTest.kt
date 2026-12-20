package dev.alessiodam.kova.login

import org.junit.Assert.assertEquals
import org.junit.Test

class LocalNetworkTest {
    @Test
    fun theHostIsFoundInAnythingPeopleType() {
        assertEquals("matrix.org", hostOf(" matrix.org "))
        assertEquals("10.0.2.2", hostOf("http://10.0.2.2:8008"))
        assertEquals("nas.lan", hostOf("https://nas.lan/path:1"))
        assertEquals("fd00::1", hostOf("http://[fd00::1]:8008"))
    }
}
