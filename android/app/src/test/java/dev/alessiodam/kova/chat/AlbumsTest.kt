package dev.alessiodam.kova.chat

import androidx.compose.ui.text.font.FontFamily
import dev.alessiodam.kova.chat.text.TextPreparer
import dev.alessiodam.kova.core.AlbumPart
import dev.alessiodam.kova.core.Deletion
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.TimelineItem
import dev.alessiodam.kova.sampleMessage
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class AlbumsTest {
    private val builder =
        RowBuilder(Clock(ZoneOffset.UTC, true), TextPreparer(FontFamily.Monospace), { _, _ -> })

    private fun albums(vararg parts: AlbumPart?, deleted: Int? = null): List<String> {
        val items = parts.mapIndexed { index, part ->
            val message = sampleMessage("$index", "Bob", index).copy(album = part)
            val gone = MessageBody.Redacted(Deletion(null, null))
            TimelineItem.Message(if (index == deleted) message.copy(body = gone) else message)
        }
        return arrange(items.map(builder::build), null).map { row ->
            when (val album = (row as ChatRow.Text).album) {
                null -> "single"
                is Album.Head -> album.members.joinToString("") { it.message.id.value }
                Album.Part -> "part"
            }
        }
    }

    @Test
    fun anAlbumReachesFromItsFirstToItsLastPicture() {
        assertEquals(
            listOf("single", "123", "part", "part", "45", "part"),
            albums(null, AlbumPart.FIRST, AlbumPart.MIDDLE, AlbumPart.LAST, AlbumPart.FIRST, AlbumPart.LAST),
        )
        assertEquals(
            listOf("02", "single", "part"),
            albums(AlbumPart.FIRST, null, AlbumPart.LAST, deleted = 1),
        )
        assertEquals(
            listOf("single", "single", "single"),
            albums(AlbumPart.FIRST, null, AlbumPart.LAST),
        )
    }

    @Test
    fun tilesFillTheWidthWithoutOverlapping() {
        for (count in 1..MOST_TILES) {
            val places = tilePlaces(count, 320f)
            assertEquals(count, places.size)
            assertEquals(320f, places.maxOf { it.right }, 0.01f)
            places.forEachIndexed { index, one ->
                assertFalse(places.drop(index + 1).any(one::overlaps))
            }
        }
    }
}
