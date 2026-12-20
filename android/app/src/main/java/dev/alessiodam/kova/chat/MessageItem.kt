package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.Reply
import dev.alessiodam.kova.core.SendState
import dev.alessiodam.kova.state.Choices
import dev.alessiodam.kova.state.LocalPreferences
import dev.alessiodam.kova.state.shownName
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.avatarShape

private val GroupGap = 14.dp
private val CompactGap = 6.dp
val LineGap = 1.dp
private val StatusSize = 16.dp

fun groupGap(look: Choices?) = if (look?.compact == true) CompactGap else GroupGap

@Composable
fun MessageItem(
    row: ChatRow.Text,
    revealed: Map<String, Set<Int>>,
    mark: Mark?,
    clock: Clock,
    showThread: Boolean,
    swipe: SwipeArea?,
) {
    val actions = LocalChatActions.current
    val message = row.message
    val members = (row.album as? Album.Head)?.members ?: listOf(row)
    val finder = remember { TileFinder() }
    val first = row.start != Start.Same
    val look = LocalPreferences.current?.now
    val gap = if (first) groupGap(look) else LineGap
    val openMenu = remember(row, actions) { { actions.openMenu(row) } }
    Row(
        Modifier
            .fillMaxWidth()
            .then(
                swipe?.let { area ->
                    Modifier.swipeToReply(area, gap) { from ->
                        actions.reply(from?.let(finder::at) ?: message.id)
                    }
                } ?: Modifier,
            )
            .onPlaced { finder.row = it }
            .padding(top = gap)
            .background(if (members.any { it.message.mentionsMe }) Palette.Field else Color.Transparent)
            .drawBehind { mark?.takeIf { row.album == null }?.let { drawRect(Palette.Selected, alpha = it.strength) } }
            .combinedClickable(
                onLongClickLabel = MENU_LABEL,
                onLongClick = openMenu,
                onClick = {},
                indication = null,
                interactionSource = null,
            )
            .padding(horizontal = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
    ) {
        val avatars = look?.showAvatars != false
        if (avatars && first) {
            val label = "Profile of ${shownName(message.senderId, message.senderName)}"
            Avatar(
                message.senderId,
                message.senderAvatar,
                Sizes.AvatarTimeline,
                Modifier
                    .padding(top = LineGap * 2)
                    .clip(avatarShape())
                    .clickable { actions.openProfile(message) }
                    .semantics { contentDescription = label },
            )
        } else if (avatars) {
            Box(Modifier.width(Sizes.AvatarTimeline))
        }
        CompositionLocalProvider(LocalMessageMenu provides openMenu) {
            Column(Modifier.weight(1f)) {
                if (first) {
                    SenderLine(
                        shownName(message.senderId, message.senderName),
                        row.time,
                        Palette.sender(message.senderId),
                    )
                }
                message.reply?.let { ReplyLine(it) }
                message.forwarded?.let {
                    val given = it.senderName ?: localPart(it.senderId)
                    Remark("Forwarded from ${shownName(it.senderId, given)}")
                }
                if (row.album == null) {
                    MessageContent(row, revealed[row.key].orEmpty())
                } else {
                    AlbumContent(members, revealed, mark, finder)
                }
                members.forEach { WithMenu(it) { Footer(it.message) } }
                if (row.album == null && message.reactions.isNotEmpty()) {
                    Reactions(message)
                }
                members.filter { showThread }.forEach { member ->
                    member.message.thread?.let { thread ->
                        WithMenu(member) { ThreadLine(thread, member.message, clock) }
                    }
                }
            }
        }
        Status(members.firstOrNull { it.message.warning != null } ?: members.last())
    }
}

@Composable
fun SenderLine(name: String, time: String, color: Color) {
    Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
        Line(
            name,
            Modifier
                .weight(1f, fill = false)
                .alignByBaseline(),
            style = LocalType.current.strong,
            color = color,
        )
        Line(time, Modifier.alignByBaseline(), style = LocalType.current.small)
    }
}

@Composable
private fun ReplyLine(reply: Reply) {
    val actions = LocalChatActions.current
    val given = reply.senderName ?: "Someone"
    val name = reply.senderId?.let { shownName(it, given) } ?: given
    val text = reply.text?.lineSequence()?.firstOrNull() ?: "Loading the original message"
    Row(
        Modifier
            .clip(Shapes.Small)
            .messageTap("Show the original") { actions.jumpTo(reply.eventId) }
            .padding(vertical = Sizes.Gap / 2),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
    ) {
        Glyph(Icons.Reply, size = StatusSize, color = Palette.Muted)
        Line("$name: $text", style = LocalType.current.label, color = Palette.Muted)
    }
}

@Composable
private fun Remark(text: String) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(Icons.Forward, size = StatusSize, color = Palette.Muted)
        Line(text, style = LocalType.current.label, color = Palette.Muted)
    }
}

@Composable
private fun Status(row: ChatRow.Text) {
    val actions = LocalChatActions.current
    val message = row.message
    val warning = message.warning
    val modifier = Modifier.padding(top = Sizes.Gap / 2)
    when {
        warning != null -> Glyph(
            Icons.ShieldAlert,
            modifier,
            StatusSize,
            Palette.Muted,
            warningText(warning),
        )
        !message.own -> Unit
        message.state == SendState.SENDING ->
            Glyph(Icons.Clock, modifier, StatusSize, Palette.Dim, "Sending")
        message.state == SendState.FAILED ->
            Glyph(Icons.AlertCircle, modifier, StatusSize, Palette.Error, "Couldn't send")
        row.lastOwn && row.readByOthers ->
            Glyph(
                Icons.CheckAll,
                Modifier
                    .clip(Shapes.Small)
                    .clickable(onClickLabel = "Who read it") { actions.showReaders(row) }
                    .then(modifier),
                StatusSize,
                Palette.TextSecondary,
                "Read",
            )
        row.lastOwn -> Glyph(Icons.Check, modifier, StatusSize, Palette.Muted, "Sent")
        else -> Box(Modifier.width(StatusSize))
    }
}
