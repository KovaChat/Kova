package dev.alessiodam.kova.calls

import dev.alessiodam.kova.core.SoundPack
import dev.alessiodam.kova.core.SoundPlace
import dev.alessiodam.kova.core.Soundboard
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CutTest {
    @Test
    fun aPartIsNeverLongerThanFifteenSecondsOrShorterThanTheLimit() {
        val cut = cutOf(20_000)
        assertEquals(Part(0, 15_000), cut.part)
        assertEquals(Part(0, 15_000), cut.drag(Grip.End, 19_000).part)
        assertEquals(Part(0, 200), cut.drag(Grip.End, 0).part)
        assertEquals(Part(14_800, 15_000), cut.drag(Grip.Start, 90_000).part)
        val late = cut.drag(Grip.Middle, 5_000)
        assertEquals(Part(5_000, 20_000), late.drag(Grip.Start, 0).part)
    }

    @Test
    fun movingThePartKeepsItsLength() {
        val cut = cutOf(20_000).drag(Grip.End, 4_000)
        assertEquals(Part(16_000, 20_000), cut.drag(Grip.Middle, 50_000).part)
        assertEquals(Part(0, 4_000), cut.drag(Grip.Middle, -9).part)
    }

    @Test
    fun aVeryShortFileStaysWhole() {
        val cut = cutOf(90)
        Grip.entries.forEach { grip ->
            listOf(-5L, 40L, 500L).forEach { assertEquals(Part(0, 90), cut.drag(grip, it).part) }
        }
    }

    @Test
    fun theWindowOfALongFileTakesThePartAlong() {
        val cut = cutOf(100_000).drag(Grip.Middle, 2_000).showFrom(40_000)
        assertEquals(Part(40_000, 70_000), cut.window)
        assertEquals(Part(42_000, 57_000), cut.part)
        assertEquals(Part(55_000, 70_000), cut.drag(Grip.Middle, 99_000).part)
        assertEquals(Part(70_000, 100_000), cut.showFrom(95_000).window)
    }

    @Test
    fun aFingerNextToANarrowPartStillFindsItsHandles() {
        assertEquals(Grip.Start, gripAt(70f, 100f, 110f, 48f))
        assertEquals(Grip.Middle, gripAt(105f, 100f, 110f, 48f))
        assertEquals(Grip.End, gripAt(150f, 100f, 110f, 48f))
        assertNull(gripAt(300f, 100f, 110f, 48f))
    }

    @Test
    fun eachBarShowsTheLoudestPeakOfItsGroup() {
        val peaks = listOf(0.1f, 0.9f, 0.2f, 0.3f)
        assertEquals(listOf(0.9f, 0.3f), bars(peaks, 4_000, Part(0, 4_000), 2))
        assertEquals(listOf(0.2f, 0.3f), bars(peaks, 4_000, Part(2_000, 4_000), 2))
    }

    @Test
    fun aRoomWithoutItsOwnPackStillOffersToAddASound() {
        val foreign = SoundPack("!space", "", "Space", emptyList(), false, false)
        val board = Soundboard("!room", listOf(foreign), true)
        assertEquals(
            listOf(null, SoundPlace("!room", "!room", "")),
            soundSections(board, "Room").map { it.adds },
        )
        val own = board.copy(packs = listOf(foreign.copy(roomId = "!room", stateKey = "x", canEdit = true)))
        assertEquals(listOf(SoundPlace("!room", "!room", "x")), soundSections(own, "Room").map { it.adds })
    }
}
