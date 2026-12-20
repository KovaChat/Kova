package dev.alessiodam.kova.state

import dev.alessiodam.kova.chat.ChatRow
import dev.alessiodam.kova.chat.drawQuote
import dev.alessiodam.kova.chat.plainOf
import dev.alessiodam.kova.core.Emoji
import dev.alessiodam.kova.core.Gif
import dev.alessiodam.kova.core.MessageCommand
import dev.alessiodam.kova.core.MessageId
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.picker.GifView
import dev.alessiodam.kova.search.SearchModel
import kotlinx.coroutines.launch

private const val NOT_ENCRYPTED =
    "That room is not encrypted. The homeserver and everyone in it can read this."
private const val QUOTE_PORTRAIT = 512

fun AppState.react(id: MessageId, with: Emoji) {
    emoji.used(with)
    client.react(id, with)
}

fun AppState.quote(row: ChatRow.Text, conversation: Conversation) {
    val message = row.message
    val name = people.name(message.senderId, message.senderName)
    val portrait = message.senderAvatar?.let { avatars.get(it, QUOTE_PORTRAIT) ?: avatars.get(it, 1) }
    launch {
        val card = drawQuote(context, message, name, plainOf(message).trim(), portrait)
        conversation.composer.files.add(listOf(card))
    }
}

fun AppState.openSearch(open: ChatModel) =
    open.show(Side.Search(SearchModel(client, rooms, people, open.room.id)))

fun AppState.showEdits(id: MessageId) {
    edits = null
    overlay = Overlay.Edits(id)
    client.message(MessageCommand.LoadEdits(id))
}

fun AppState.showSource(id: MessageId) {
    source = null
    overlay = Overlay.Source(id)
    client.message(MessageCommand.LoadSource(id))
}

fun AppState.forward(id: MessageId, to: RoomSummary) {
    if (chat?.room?.encrypted == true && !to.encrypted) {
        overlay = Overlay.Confirm(
            "Forward to a room without encryption?",
            "Forward",
            NOT_ENCRYPTED,
        ) { client.forward(id, to.id) }
    } else {
        client.forward(id, to.id)
    }
}

fun AppState.sendGif(gif: Gif, view: GifView, room: RoomSummary, conversation: Conversation) {
    val send = {
        gifs.send(gif, view, conversation.rootId)
        conversation.composer.showNewest()
    }
    if (gif.encrypted != null && !room.encrypted) {
        overlay = Overlay.Confirm(
            "Send to a room without encryption?",
            "Send",
            NOT_ENCRYPTED,
            onAccept = send,
        )
    } else {
        send()
    }
}
