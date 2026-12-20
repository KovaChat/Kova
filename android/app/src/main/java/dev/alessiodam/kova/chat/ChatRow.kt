package dev.alessiodam.kova.chat

import androidx.compose.runtime.Immutable
import dev.alessiodam.kova.chat.text.PreparedText
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.SendState
import dev.alessiodam.kova.core.Verb
import dev.alessiodam.kova.theme.Icon

enum class Start { Day, Group, Same }

@Immutable
sealed interface ChatRow {
    val key: String

    data class Day(override val key: String, val label: String) : ChatRow

    data class Text(
        val message: Message,
        override val key: String,
        val time: String,
        val text: PreparedText?,
        val start: Start = Start.Group,
        val unreadStart: Boolean = false,
        val readByOthers: Boolean = false,
        val lastOwn: Boolean = false,
        val album: Album? = null,
    ) : ChatRow {
        val opensUnread get() = when (album) {
            null -> unreadStart
            is Album.Head -> album.members.any { it.unreadStart }
            Album.Part -> false
        }

        fun holds(key: String?) =
            if (album is Album.Head) album.members.any { it.key == key } else this.key == key

        val sending get() = message.own && message.state == SendState.SENDING
    }

    data class Change(
        override val key: String,
        val icon: Icon,
        val text: String,
        val time: String,
        val verb: Verb?,
        val subject: String,
        val run: Run? = null,
    ) : ChatRow
}

@Immutable
data class Run(val head: String, val summary: String, val size: Int)
