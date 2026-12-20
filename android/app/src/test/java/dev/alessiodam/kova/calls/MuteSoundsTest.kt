package dev.alessiodam.kova.calls

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MuteSoundsTest {
    private val both = listOf(false, true)

    @Test
    fun eachChoiceSoundsOnceWhateverTheOtherOneIs() {
        for (on in both) {
            for (other in both) {
                val mute = AskedSound(muted = on)
                assertNull(mute.answer(!on, other))
                assertEquals(if (on) MuteSound.MUTE else MuteSound.UNMUTE, mute.answer(on, other))
                assertNull(mute.answer(on, other))
                val deafen = AskedSound(deafened = on)
                assertNull(deafen.answer(other, !on))
                assertEquals(if (on) MuteSound.DEAFEN else MuteSound.UNDEAFEN, deafen.answer(other, on))
                assertNull(deafen.answer(other, on))
            }
        }
    }

    @Test
    fun twoQuickChoicesBothSound() {
        val asked = AskedSound(muted = true, deafened = true)
        assertEquals(MuteSound.MUTE, asked.answer(muted = true, deafened = false))
        assertEquals(MuteSound.DEAFEN, asked.answer(muted = true, deafened = true))
    }

    @Test
    fun changesNobodyAskedForAreSilent() {
        for (muted in both) {
            for (deafened in both) assertNull(AskedSound().answer(muted, deafened))
        }
    }
}
