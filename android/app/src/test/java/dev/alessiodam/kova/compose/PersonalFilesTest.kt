package dev.alessiodam.kova.compose

import dev.alessiodam.kova.core.PersonalData
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PersonalFilesTest {
    @Test
    fun filesOfOneSendAreAskedAboutTogether() {
        val place = PersonalData(location = true, identity = false, removable = true)
        val fixedName = PersonalData(location = false, identity = true, removable = false)
        assertNull(personalFiles(listOf(null, null)))
        val one = personalFiles(listOf(null, place))!!
        assertEquals("This file contains location data", one.title)
        assertEquals("Whoever gets it can find out where it was taken.", one.hint(directly = true))
        val both = personalFiles(listOf(place, null, fixedName))!!
        assertEquals(PersonalFiles(PersonalData(true, true, false), 2), both)
        assertEquals(
            "Everybody in the room can find out where they were taken. Kova can't remove it.",
            both.hint(directly = false),
        )
        assertEquals("Keep personal data", personalFiles(listOf(fixedName))!!.keep)
    }
}
