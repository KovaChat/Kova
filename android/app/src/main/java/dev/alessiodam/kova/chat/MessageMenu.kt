package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.text.Emoticon
import dev.alessiodam.kova.core.Emoji
import dev.alessiodam.kova.core.MediaVisibility
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Separator
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.fixedSize
import dev.alessiodam.kova.ui.withColorCross

private val QuickSize = 48.dp
private val QuickGlyph = 24.dp

enum class MessageAction(val icon: Icon, val label: String, val danger: Boolean = false) {
    Reply(Icons.Reply, "Reply"),
    OpenThread(Icons.Thread, "Open thread"),
    CreateThread(Icons.Thread, "Create thread"),
    Edit(Icons.Edit, "Edit message"),
    ShowMedia(Icons.Eye, "Show"),
    HideMedia(Icons.EyeOff, "Hide"),
    CopyText(Icons.Copy, "Copy text"),
    SelectText(Icons.Menu, "Select text"),
    Favorite(Icons.StarOutline, "Add to favorite GIFs"),
    Unfavorite(Icons.Star, "Remove from favorite GIFs"),
    CopyEmoji(Icons.ImagePlus, "Copy to pack"),
    Forward(Icons.Forward, "Forward"),
    Quote(Icons.Quote, "Quote as image"),
    Readers(Icons.CheckAll, "Read by"),
    CopyLink(Icons.Link, "Copy message link"),
    Pin(Icons.Pin, "Pin message"),
    Unpin(Icons.PinOff, "Unpin message"),
    Source(Icons.Source, "View source"),
    Report(Icons.Flag, "Report message", danger = true),
    Delete(Icons.Delete, "Delete message", danger = true),
}

private val SheetActions = setOf(
    MessageAction.SelectText,
    MessageAction.CopyEmoji,
    MessageAction.Forward,
    MessageAction.Readers,
    MessageAction.Source,
    MessageAction.Report,
    MessageAction.Delete,
)

@Immutable
data class MenuRights(
    val room: RoomRights? = null,
    val canWrite: Boolean = true,
    val pinned: Boolean = false,
    val inThread: Boolean = false,
    val favorite: Boolean? = null,
)

val Message.replyable get() = body !is MessageBody.Redacted

fun messageActions(row: ChatRow.Text, rights: MenuRights): List<MessageAction> = buildList {
    val message = row.message
    val sent = message.id.sent
    val deleted = !message.replyable
    val poll = message.body as? MessageBody.Poll
    val hasText = row.text != null
    if (!deleted && rights.canWrite) {
        add(MessageAction.Reply)
    }
    if (sent && !rights.inThread && message.thread != null) {
        add(MessageAction.OpenThread)
    } else if (sent && !rights.inThread && !deleted && rights.canWrite) {
        add(MessageAction.CreateThread)
    }
    val mayEdit = rights.canWrite && (poll == null || rights.room.allows(RoomRights::sendPolls))
    if (message.editable && mayEdit && (hasText || poll?.value?.ended == false)) {
        add(MessageAction.Edit)
    }
    if (sent) {
        when (message.media) {
            MediaVisibility.HIDDEN -> add(MessageAction.ShowMedia)
            MediaVisibility.SHOWN -> add(MessageAction.HideMedia)
            MediaVisibility.NONE -> Unit
        }
    }
    if (row.hasCustomEmoji()) {
        add(MessageAction.CopyEmoji)
    }
    if (hasText) {
        add(MessageAction.CopyText)
        add(MessageAction.SelectText)
    }
    when (rights.favorite) {
        true -> add(MessageAction.Unfavorite)
        false -> add(MessageAction.Favorite)
        null -> Unit
    }
    if (!deleted && sent) {
        add(MessageAction.Forward)
    }
    if (hasText && rights.canWrite) {
        add(MessageAction.Quote)
    }
    if (sent && row.readByOthers) {
        add(MessageAction.Readers)
    }
    if (sent) {
        add(MessageAction.CopyLink)
    }
    val canPin = rights.room.allows(RoomRights::pin)
    if (sent && canPin && rights.pinned) {
        add(MessageAction.Unpin)
    } else if (sent && canPin && !deleted) {
        add(MessageAction.Pin)
    }
    if (sent) {
        add(MessageAction.Source)
    }
    if (!deleted) {
        if (sent && !message.own) {
            add(MessageAction.Report)
        }
        val right = if (message.own) RoomRights::redactOwn else RoomRights::redactOthers
        if (!sent || rights.room.allows(right)) {
            add(MessageAction.Delete)
        }
    }
}

private fun ChatRow.Text.hasCustomEmoji() =
    (message.body as? MessageBody.Image)?.value?.let { it.sticker && !it.media.hidden } == true ||
        message.reactions.any { it.media?.hidden == false } ||
        (message.body as? MessageBody.Text)?.rich?.blocks.orEmpty()
            .any { block -> block.spans.any { it.emoticon != null } }

private fun labelOf(action: MessageAction, message: Message) = when (action) {
    MessageAction.ShowMedia, MessageAction.HideMedia -> "${action.label} ${mediaWord(message)}"
    else -> action.label
}

@Composable
fun MessageMenu(
    row: ChatRow.Text,
    rights: MenuRights,
    quick: List<Emoji>,
    onReact: (Emoji) -> Unit,
    onMoreEmoji: () -> Unit,
    onAction: (MessageAction) -> Unit,
    onClosed: () -> Unit,
) {
    Sheet(onClosed) { sheet ->
        if (row.message.replyable && rights.room.allows(RoomRights::react)) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = Sizes.Gap)
                    .padding(bottom = Sizes.Gap),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                quick.forEach { emoji ->
                    QuickTile(emoji.shortcode ?: emoji.key, { sheet.close { onReact(emoji) } }) {
                        QuickEmoji(emoji)
                    }
                }
                QuickTile("More reactions", { sheet.step(onMoreEmoji) }) { Glyph(Icons.Emoji) }
            }
            Separator(Modifier.padding(bottom = Sizes.Gap / 2))
        }
        messageActions(row, rights).forEach { action ->
            val leave = if (action in SheetActions) sheet.step else sheet.close
            MenuRow(
                action.icon,
                labelOf(action, row.message),
                { leave { onAction(action) } },
                danger = action.danger,
            )
        }
    }
}

@Composable
private fun QuickTile(label: String, onClick: () -> Unit, content: @Composable () -> Unit) {
    Box(
        Modifier
            .size(QuickSize)
            .clip(Shapes.Small)
            .background(Palette.Field)
            .clickable(onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) { content() }
}

@Composable
private fun QuickEmoji(emoji: Emoji) {
    val media = emoji.media
    if (media == null) {
        BasicText(
            emoji.key.withColorCross(),
            style = LocalType.current.body.copy(fontSize = fixedSize(QuickGlyph)),
            softWrap = false,
        )
    } else {
        Emoticon(media, emoji.key, Modifier.size(QuickGlyph))
    }
}

@Composable
fun SelectTextSheet(text: String, onClosed: () -> Unit) {
    Sheet(onClosed, title = "Select text") {
        SelectionContainer {
            BasicText(
                text,
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = Sizes.Gap, vertical = Sizes.Gap),
                style = LocalType.current.body,
            )
        }
    }
}
