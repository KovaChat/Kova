package dev.alessiodam.kova.chat

import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.text.AnnotatedString
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.ChatModel
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.state.jumpTo
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.Note

@Composable
fun PinsPane(state: AppState, chat: ChatModel) {
    val pinned = chat.pinned
    ListPane("Pinned messages", chat::closeSide) {
        if (pinned.isEmpty()) {
            item("note") {
                Note(
                    if (chat.pins.isEmpty()) {
                        "This room has no pinned messages yet."
                    } else {
                        "Loading pinned messages"
                    },
                )
            }
        }
        items(pinned, { it.key }) { row ->
            val message = row.message
            MessageEntry(
                message.senderId,
                message.senderName,
                message.senderAvatar,
                state.clock.moment(message.timestampMs),
                AnnotatedString(previewText(message)),
                { state.jumpTo(chat.room.id, message.id.value) },
                trailing = {
                    if (chat.room.rights.allows(RoomRights::pin)) {
                        IconButton(
                            Icons.PinOff,
                            "Unpin",
                            { state.client.pin(message.id, false) },
                        )
                    }
                },
            )
        }
    }
}
