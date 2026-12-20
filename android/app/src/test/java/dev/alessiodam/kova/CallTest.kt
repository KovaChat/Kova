package dev.alessiodam.kova

import dev.alessiodam.kova.calls.Grid
import dev.alessiodam.kova.calls.callLength
import dev.alessiodam.kova.calls.gridFor
import dev.alessiodam.kova.calls.isInCallElsewhere
import dev.alessiodam.kova.calls.readVolume
import dev.alessiodam.kova.calls.writtenVolume
import dev.alessiodam.kova.core.CallMember
import dev.alessiodam.kova.core.PersonVolume
import dev.alessiodam.kova.device.calls.sharedSides
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CallTest {
    @Test
    fun tilesFollowTheShapeOfTheScreen() {
        assertEquals(Grid(1, 2), gridFor(2, 400f, 700f))
        assertEquals(Grid(2, 1), gridFor(2, 800f, 360f))
        assertEquals(Grid(2, 2), gridFor(4, 400f, 600f))
        (1..25).forEach { count ->
            val grid = gridFor(count, 400f, 700f)
            assertTrue(grid.columns * grid.rows >= count)
        }
    }

    @Test
    fun sharedScreensShrinkToEvenSides() {
        assertEquals(720 to 1600, sharedSides(1080, 2400))
        assertEquals(1600 to 720, sharedSides(2400, 1080))
        assertEquals(600 to 1000, sharedSides(601, 1001))
    }

    @Test
    fun savedVolumesComeBackAndDamagedOnesAreDropped() {
        val volume = PersonVolume(true, 150u, 0u, 70u)
        assertEquals(volume, readVolume(writtenVolume(volume)))
        listOf("", "true 100", "yes 100 100", "true -1 100", "true 1 1 x", null, 5).forEach {
            assertNull(readVolume(it))
        }
    }

    @Test
    fun volumesSavedBeforeTheSoundboardKeepItAtFull() {
        assertEquals(PersonVolume(false, 50u, 80u, 100u), readVolume("false 50 80"))
    }

    @Test
    fun onlyACallOnAnotherDeviceAsksBeforeJoining() {
        val me = CallMember("@me:localhost", "Me", null)
        val room = sampleRoom("room").copy(callMembers = listOf(me))
        assertTrue(isInCallElsewhere(room, me.userId, null))
        assertTrue(isInCallElsewhere(room, me.userId, "other"))
        assertFalse(isInCallElsewhere(room, me.userId, "room"))
        assertFalse(isInCallElsewhere(room, "@you:localhost", null))
    }

    @Test
    fun longCallsShowHours() {
        assertEquals("0:07", callLength(7))
        assertEquals("1:02:05", callLength(3725))
    }
}
