package dev.alessiodam.kova

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import dev.alessiodam.kova.core.OwnProfile
import dev.alessiodam.kova.core.Presence
import dev.alessiodam.kova.core.ProfileCommand
import dev.alessiodam.kova.settings.ProfileEditor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ProfileEditorTest {
    private val own = OwnProfile("@a:b", "Ina", null, "Europe/Rome", null, null, Presence.IDLE, "Busy")
    private val editor = ProfileEditor().also { it.fill(own) }

    @Test
    fun onlyWhatChangedIsSaved() {
        assertTrue(editor.changes().isEmpty())
        editor.status.setTextAndPlaceCursorAtEnd(" ")
        assertEquals(listOf(ProfileCommand.SetPresence(Presence.IDLE, null)), editor.changes())
        editor.reset()
        editor.showsTime = false
        assertEquals(listOf(ProfileCommand.SetTimeZone(null)), editor.changes())
    }

    @Test
    fun aChangeFromAnotherDeviceKeepsTheFieldYouTouched() {
        editor.name.setTextAndPlaceCursorAtEnd("Mine")
        editor.fill(own.copy(name = "Theirs", pronouns = "she/her", timeZone = null))
        assertEquals("Mine", editor.name.text.toString())
        assertEquals("she/her", editor.pronouns.text.toString())
        assertFalse(editor.showsTime)
        assertEquals(listOf(ProfileCommand.SetName("Mine")), editor.changes())
    }

    @Test
    fun anUnknownTimeZoneIsRefused() {
        editor.timeZone.setTextAndPlaceCursorAtEnd("Mars/Base")
        assertFalse(editor.check())
        editor.reset()
        assertTrue(editor.check())
    }
}
