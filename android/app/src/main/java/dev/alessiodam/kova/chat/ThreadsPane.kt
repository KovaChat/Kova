package dev.alessiodam.kova.chat

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import dev.alessiodam.kova.core.ThreadCommand
import dev.alessiodam.kova.core.ThreadEntry
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.ChatModel
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.TextLink

@Composable
fun ThreadsPane(state: AppState, chat: ChatModel) {
    val threads = chat.threads
    ListPane("Threads", chat::closeSide) {
        if (threads.isNullOrEmpty()) {
            item("note") {
                Note(if (threads == null) "Loading threads" else "This room has no threads yet.")
            }
        }
        items(threads.orEmpty(), { it.rootId }) { thread ->
            val root = thread.root
            MessageEntry(
                root.senderId,
                root.senderName,
                root.senderAvatar,
                state.clock.moment(root.timestampMs),
                AnnotatedString(root.text),
                { chat.openThread(thread.rootId) },
                lines = 2,
                below = { Latest(thread, state.clock) },
            )
        }
        if (chat.moreThreads) {
            item("more") {
                TextLink("Older threads", { state.client.thread(ThreadCommand.LoadMoreThreads) })
            }
        }
    }
}

@Composable
private fun Latest(thread: ThreadEntry, clock: Clock) {
    val style = LocalType.current.label
    Row(
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Line(
            repliesLabel(thread.replies),
            style = if (thread.unread) style.copy(fontWeight = FontWeight.SemiBold) else style,
            color = if (thread.unread) Palette.TextBright else Palette.TextSecondary,
        )
        thread.latest?.let { latest ->
            Avatar(latest.senderId, latest.senderAvatar, Sizes.AvatarSmall)
            Line(latest.text, Modifier.weight(1f), style = style)
            Line(clock.moment(latest.timestampMs), style = LocalType.current.small)
        }
    }
}

fun repliesLabel(count: UInt) = if (count == 1u) "1 reply" else "$count replies"
