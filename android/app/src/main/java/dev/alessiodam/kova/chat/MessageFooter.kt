package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.text.Emoticon
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.Reaction
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.SendState
import dev.alessiodam.kova.core.ThreadSummary
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.TextLink

private val ChipHeight = 32.dp
private val ChipEmoji = 18.dp
private val ChipLabel = 140.dp
private val ThreadWidth = 420.dp

@Composable
fun Footer(message: Message) {
    val actions = LocalChatActions.current
    if (message.state == SendState.SENT) {
        if (message.edited) {
            Text(
                "Edited",
                Modifier
                    .clip(Shapes.Small)
                    .messageTap { actions.showEdits(message.id) }
                    .padding(vertical = LineGap * 2),
                style = LocalType.current.small,
            )
        }
        return
    }
    val failed = message.state == SendState.FAILED
    val note = message.failure ?: message.uploadPercent?.let { "Uploading $it%" } ?: return
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Sizes.Padding),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            note,
            if (failed) Modifier.fillMaxWidth() else Modifier,
            style = LocalType.current.label,
            color = if (failed) Palette.Error else Palette.Muted,
        )
        if (failed && actions.rights.allows(RoomRights::sendMessages)) {
            TextLink("Try again", { actions.retry(message.id) })
        }
        TextLink(if (failed) "Delete" else "Cancel", { actions.cancel(message.id) })
    }
}

@Composable
fun Reactions(message: Message) {
    FlowRow(
        Modifier.padding(top = Sizes.Gap / 2),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
    ) {
        message.reactions.forEach { ReactionChip(it, message) }
    }
}

@Composable
private fun ReactionChip(reaction: Reaction, message: Message) {
    val actions = LocalChatActions.current
    val right = if (reaction.mine) RoomRights::redactOwn else RoomRights::react
    val mayChange = actions.rights.allows(right)
    val color = if (reaction.mine) Palette.TextBright else Palette.TextSecondary
    Row(
        Modifier
            .clip(Shapes.Small)
            .background(if (reaction.mine) Palette.AccentField else Palette.Field)
            .combinedClickable(
                onLongClickLabel = "Who reacted",
                onLongClick = { actions.showReactions(message) },
                onClickLabel = if (mayChange) null else "Who reacted",
                onClick = {
                    if (mayChange) actions.react(message.id, reaction) else actions.showReactions(message)
                },
            )
            .defaultMinSize(minHeight = ChipHeight)
            .padding(horizontal = Sizes.Gap)
            .semantics(mergeDescendants = true) {
                if (reaction.mine) contentDescription = "You reacted"
            },
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val media = reaction.media
        if (media == null) {
            Line(
                reaction.key,
                Modifier.widthIn(max = ChipLabel),
                style = LocalType.current.label,
                color = color,
            )
        } else if (media.hidden) {
            Glyph(Icons.Image, size = ChipEmoji, color = color, label = "Hidden picture")
        } else {
            Emoticon(media, reaction.key, Modifier.size(ChipEmoji))
        }
        Line(reaction.count.toString(), style = LocalType.current.label, color = color)
    }
}

@Composable
fun ThreadLine(thread: ThreadSummary, message: Message, clock: Clock) {
    val actions = LocalChatActions.current
    Row(
        Modifier
            .padding(top = Sizes.Gap / 2)
            .widthIn(max = ThreadWidth)
            .clip(Shapes.Small)
            .background(Palette.Field)
            .messageTap("Open the thread") { actions.openThread(message.id.value) }
            .defaultMinSize(minHeight = Sizes.Row)
            .padding(horizontal = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(Icons.Thread, size = Sizes.AvatarSmall)
        Line(
            repliesLabel(thread.replies),
            style = LocalType.current.label.copy(fontWeight = FontWeight.SemiBold),
            color = Palette.Text,
        )
        thread.latest?.let { latest ->
            Avatar(latest.senderId, latest.senderAvatar, Sizes.AvatarSmall)
            Line(latest.text, Modifier.weight(1f), style = LocalType.current.label)
            Line(clock.time(latest.timestampMs), style = LocalType.current.small)
        }
    }
}
