package dev.alessiodam.kova.chat

import java.time.LocalDate
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Test

class JumpToDateTest {
    private val hour = 3_600_000uL

    private fun hours(date: String): ULong {
        val (from, until) = dayIn(ZoneId.of("Europe/Rome"), LocalDate.parse(date))
        return (until - from) / hour
    }

    @Test
    fun aDayLastsFromMidnightToMidnightWhereYouAre() {
        assertEquals(24uL, hours("2026-12-16"))
        assertEquals(23uL, hours("2026-03-29"))
        assertEquals(25uL, hours("2026-10-25"))
        assertEquals(0uL to 23uL * hour, dayIn(ZoneId.of("Europe/Rome"), LocalDate.parse("1970-01-01")))
    }
}
