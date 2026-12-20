package dev.alessiodam.kova

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import dev.alessiodam.kova.calls.focusedPlaces
import dev.alessiodam.kova.calls.gridPlaces
import dev.alessiodam.kova.chat.pulled
import dev.alessiodam.kova.chat.startsReply
import dev.alessiodam.kova.media.cropped
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MotionTest {
    @Test
    fun aMessageFollowsTheFingerAndThenResists() {
        assertEquals(0f, pulled(-20f, 56f))
        assertEquals(40f, pulled(40f, 56f))
        assertEquals(66f, pulled(96f, 56f))
    }

    @Test
    fun onlyAClearDragToTheLeftStartsAReply() {
        assertNull(startsReply(Offset(-7f, 0f), 8f))
        assertEquals(true, startsReply(Offset(-12f, 5f), 8f))
        assertEquals(false, startsReply(Offset(-10f, 9f), 8f))
        assertEquals(false, startsReply(Offset(12f, 0f), 8f))
        assertEquals(false, startsReply(Offset(0f, -12f), 8f))
    }

    @Test
    fun aPictureIsCroppedAndNotStretched() {
        val crop = cropped(Size(200f, 100f), Size(50f, 50f))
        assertEquals(0.5f, crop.scale)
        assertEquals(Rect(50f, 0f, 150f, 100f), crop.part)
    }

    @Test
    fun theLastRowOfTilesIsFilled() {
        val places = gridPlaces(listOf("a", "b", "c"), Size(410f, 410f), 10f).at
        assertEquals(Rect(0f, 0f, 200f, 200f), places["a"])
        assertEquals(Rect(0f, 210f, 410f, 410f), places["c"])
    }

    @Test
    fun theStripScrollsOnlyAsFarAsItsLastTile() {
        val stage = Size(100f, 200f)
        val places = focusedPlaces("a", listOf("b", "c"), stage, Size(60f, 80f), 10f)
        assertEquals(Rect(0f, 0f, 100f, 110f), places.at["a"])
        assertEquals(30f, places.overflow)
        assertEquals(0f, focusedPlaces("a", emptyList(), stage, Size(60f, 80f), 10f).overflow)
    }
}
