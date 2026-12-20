package dev.alessiodam.kova.chat

import androidx.compose.ui.text.font.FontFamily
import dev.alessiodam.kova.chat.text.TextPreparer
import dev.alessiodam.kova.core.Deletion
import dev.alessiodam.kova.core.Gif
import dev.alessiodam.kova.core.Image
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.MediaVisibility
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.MessageId
import dev.alessiodam.kova.core.TimelineItem
import dev.alessiodam.kova.picker.gifIn
import dev.alessiodam.kova.sampleMessage
import dev.alessiodam.kova.sampleRights
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MessageMenuTest {
    private val builder = RowBuilder(
        Clock(ZoneOffset.UTC, true),
        TextPreparer(FontFamily.Monospace),
        { _, _ -> },
    )

    private fun actions(message: Message, rights: MenuRights = MenuRights()) =
        messageActions(builder.build(TimelineItem.Message(message)) as ChatRow.Text, rights)

    @Test
    fun othersMessagesCanBeReportedButOnlyDeletedWithTheRight() {
        val message = sampleMessage("a", "Bob", 0)
        assertTrue(MessageAction.Report in actions(message))
        assertFalse(MessageAction.Delete in actions(message, MenuRights(sampleRights(false))))
        assertFalse(MessageAction.Edit in actions(message))
        assertTrue(MessageAction.Delete in actions(message, MenuRights(sampleRights(false).copy(redactOthers = true))))
    }

    @Test
    fun whereYouMayNotWriteTheMenuOffersNothingToSend() {
        val shown = actions(
            sampleMessage("a", "alice", 0).copy(own = true, editable = true),
            MenuRights(sampleRights(false), canWrite = false),
        )
        val writing = setOf(
            MessageAction.Reply,
            MessageAction.CreateThread,
            MessageAction.Edit,
            MessageAction.Quote,
            MessageAction.Pin,
            MessageAction.Delete,
        )
        assertTrue(shown.none { it in writing })
        assertTrue(MessageAction.CopyText in shown)
    }

    @Test
    fun onlySentMessagesCanShowOrHideTheirMedia() {
        val hidden = sampleMessage("a", "Bob", 0).copy(media = MediaVisibility.HIDDEN)
        assertTrue(MessageAction.ShowMedia in actions(hidden))
        assertTrue(MessageAction.HideMedia in actions(hidden.copy(media = MediaVisibility.SHOWN)))
        assertFalse(MessageAction.ShowMedia in actions(hidden.copy(id = MessageId("a", false))))
        assertFalse(MessageAction.HideMedia in actions(sampleMessage("b", "Bob", 0)))
    }

    @Test
    fun onlySentPicturesAndLinkedGifsCanBeFavorites() {
        val media = MediaRef("mxc://localhost/cat", null, false)
        val image = Image(media, "cat.gif", 2u, 1u, null, true, null, null, false)
        val picture = sampleMessage("a", "Bob", 0, MessageBody.Image(image))
        val linked = Gif("https://gifs/cat", "https://gifs/cat.gif", 2u, 1u, null, false, null)
        assertEquals(media.key, gifIn(picture, null)?.url)
        assertEquals(linked.url, gifIn(sampleMessage("b", "Bob", 0), linked)?.url)
        assertNull(gifIn(sampleMessage("c", "Bob", 0), null))
        assertNull(gifIn(picture.copy(id = MessageId("a", false)), null))
        assertTrue(MessageAction.Favorite in actions(picture, MenuRights(favorite = false)))
        assertTrue(MessageAction.Unfavorite in actions(picture, MenuRights(favorite = true)))
    }

    @Test
    fun deletedMessagesKeepOnlyTheirLinkAndSource() {
        val message = sampleMessage("a", "Bob", 0, MessageBody.Redacted(Deletion(null, null)))
        val expected = listOf(MessageAction.CopyLink, MessageAction.Source)
        assertEquals(expected, actions(message, MenuRights(sampleRights(true))))
    }
}
