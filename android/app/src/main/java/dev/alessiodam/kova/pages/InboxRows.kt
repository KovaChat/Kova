package dev.alessiodam.kova.pages

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.InboxEntry
import dev.alessiodam.kova.search.highlighted
import dev.alessiodam.kova.state.AppState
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

private const val TEXT_LINES = 2
private val DotSize = 6.dp
private val DotLine = 22.dp

@Composable
fun RoomHeading(state: AppState, row: InboxRow.Room, onRead: () -> Unit) {
    val room = state.rooms.room(row.id)
    val direct = room?.directUser
    Row(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = Sizes.Row)
            .padding(start = Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (direct != null || room?.avatar != null) {
            Avatar(direct ?: row.id, room.avatar, Sizes.AvatarSmall)
        } else {
            Glyph(Icons.Channel, size = Sizes.AvatarSmall, color = Palette.Muted)
        }
        Row(
            Modifier
                .weight(1f)
                .semantics(mergeDescendants = true) { heading() },
            horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
        ) {
            val name = direct?.let(state::personName) ?: room?.name ?: row.name
            Line(name, shrinking().alignByBaseline(), style = LocalType.current.strong)
            state.rooms.spaces.firstOrNull { row.id in it.rooms }?.let {
                Line(it.name, shrinking().alignByBaseline(), style = LocalType.current.small)
            }
        }
        if (row.unread) {
            SmallAction("Mark as read", onRead)
        }
    }
}

@Composable
fun InboxEntryRow(state: AppState, entry: InboxEntry, onOpen: () -> Unit) {
    val ownNames = listOfNotNull(state.rooms.view.own?.name, state.people.userId)
    val words = markedWords(entry.reason, ownNames)
    val nameShown = words.any { it.isNotEmpty() && entry.text.contains(it, ignoreCase = true) }
    val time = state.clock.time(entry.timestampMs)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(Shapes.Small)
            .clickable(onClick = onOpen)
            .padding(Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        UnreadDot(entry.read)
        val text = @Composable { modifier: Modifier ->
            val color = if (entry.read) Palette.TextSecondary else Palette.Text
            Text(
                highlighted(entry.text, words),
                modifier,
                style = LocalType.current.body.copy(color = color),
                lines = TEXT_LINES,
            )
        }
        if (state.rooms.room(entry.roomId)?.directUser != null) {
            Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
                text(shrinking().alignByBaseline())
                Line(time, Modifier.alignByBaseline(), style = LocalType.current.small)
            }
            return@Row
        }
        Avatar(entry.senderId, entry.senderAvatar, Sizes.AvatarTimeline)
        Column(Modifier.weight(1f)) {
            Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
                Line(
                    shownName(entry.senderId, entry.senderName),
                    shrinking().alignByBaseline(),
                    style = LocalType.current.strong,
                    color = Palette.sender(entry.senderId),
                )
                val small = LocalType.current.small
                Line(time, Modifier.alignByBaseline(), style = small)
                reasonText(entry.reason, nameShown)?.let {
                    Line(it, shrinking().alignByBaseline(), style = small)
                }
            }
            text(Modifier)
        }
    }
}

@Composable
fun SmallAction(label: String, onClick: () -> Unit) {
    Box(
        Modifier
            .height(Sizes.Row)
            .clip(Shapes.Small)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = Sizes.FieldPadding),
        contentAlignment = Alignment.Center,
    ) {
        Line(label, style = LocalType.current.label)
    }
}

@Composable
private fun UnreadDot(read: Boolean) {
    Box(
        Modifier
            .width(Sizes.AvatarSmall)
            .height(DotLine),
        contentAlignment = Alignment.Center,
    ) {
        if (!read) {
            Box(
                Modifier
                    .size(DotSize)
                    .background(Palette.TextBright, CircleShape)
                    .semantics { contentDescription = "Unread" },
            )
        }
    }
}

private fun RowScope.shrinking() = Modifier.weight(1f, fill = false)
