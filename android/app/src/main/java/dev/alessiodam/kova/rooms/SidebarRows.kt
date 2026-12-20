package dev.alessiodam.kova.rooms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.calls.LocalCall
import dev.alessiodam.kova.calls.SilencedMark
import dev.alessiodam.kova.calls.VoiceMarks
import dev.alessiodam.kova.state.LocalPeople
import dev.alessiodam.kova.state.shownName
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.TextLink

private val Indent = 12.dp
private const val DEEPEST_INDENT = 3
private val MarkSize = 18.dp
private val NoteIcon = 16.dp
private val Ring = 2.dp
private const val QUIET = 0.6f

private fun indent(level: Int): Dp = Indent * level.coerceAtMost(DEEPEST_INDENT)

@Composable
fun SidebarItem(row: SidebarRow, view: RoomsView, actions: RoomsActions) {
    when (row) {
        SidebarRow.Inbox -> PageRow(Icons.BellOutline, "Inbox", bright = false, "") {
            actions.open(row)
        }
        is SidebarRow.MyDevices -> PageRow(
            Icons.Send,
            "My devices",
            row.unread,
            if (row.unread) UNREAD_DOT else "",
            selected = view.openRoom == row.key,
        ) { actions.open(row) }
        is SidebarRow.Invites -> {
            PageRow(Icons.Email, "Invites", bright = true, row.count.toString()) {
                actions.open(row)
            }
        }
        is SidebarRow.Header -> SectionLabel(row.title)
        is SidebarRow.Category -> SectionLabel(
            row.name,
            Modifier
                .combinedClickable(onLongClick = { actions.categoryMenu(row) }) {
                    actions.categoryMenu(row)
                }
                .padding(start = indent(row.depth)),
        )
        is SidebarRow.Parent -> Row(verticalAlignment = Alignment.Bottom) {
            SectionLabel(row.name, Modifier.weight(1f))
            if (row.space.id in view.joining) {
                Line("Joining", style = LocalType.current.label, color = Palette.Dim)
            } else {
                TextLink("Join space", { actions.open(row) })
            }
        }
        is SidebarRow.Room -> RoomItem(
            row,
            selected = row.room.id == view.openRoom,
            joining = row.room.id in view.joining,
            presence = row.room.directUser?.let { user ->
                presenceColor(LocalPeople.current?.presence?.get(user)?.presence)
            },
            actions,
        )
        is SidebarRow.Caller -> RowFrame(
            indent(row.level) + Sizes.Padding * 2,
            selected = false,
            onClick = { actions.open(row) },
            onLongClick = { actions.callerMenu(row) },
        ) {
            val voice = LocalCall.current?.voice(row.roomId, row.userId)
            val ring = if (voice?.speaking == true) Palette.Live else Color.Transparent
            Box(
                Modifier
                    .border(Ring, ring, Shapes.Small)
                    .padding(Ring)
                    .alpha(if (voice?.muted == true) QUIET else 1f),
            ) { Avatar(row.userId, row.avatar, Sizes.AvatarSmall) }
            Line(
                shownName(row.userId, row.name),
                Modifier.weight(1f),
                style = LocalType.current.label,
            )
            if (LocalCall.current?.volumes?.of(row.userId)?.muted == true) SilencedMark()
            voice?.let { VoiceMarks(it) }
        }
    }
}

@Composable
private fun PageRow(
    icon: Icon,
    label: String,
    bright: Boolean,
    note: String,
    selected: Boolean = false,
    onClick: () -> Unit,
) {
    RowFrame(0.dp, selected, onClick) {
        Mark { Glyph(icon) }
        Title(label, if (bright || selected) Palette.TextBright else Palette.TextSecondary, bright || selected)
        NoteText(note, Palette.TextBright)
    }
}

@Composable
private fun RoomItem(
    row: SidebarRow.Room,
    selected: Boolean,
    joining: Boolean,
    presence: Color?,
    actions: RoomsActions,
) {
    val room = row.room
    val bright = room.unread || room.live
    val color = when {
        selected -> Palette.TextBright
        bright -> Palette.Text
        room.joined && !room.muted -> Palette.TextSecondary
        else -> Palette.Dim
    }
    RowFrame(
        indent(room.level),
        selected,
        onClick = { actions.open(row) },
        onLongClick = { actions.roomMenu(room) },
    ) {
        Mark {
            val symbol = if (room.live) Palette.Live else Palette.Muted
            when {
                room.direct -> Avatar(
                    room.directUser ?: room.id,
                    room.avatar,
                    Sizes.AvatarList,
                    presence = presence,
                )
                room.avatar != null && !room.voice ->
                    Avatar(room.id, room.avatar, Sizes.AvatarList)
                room.voice || room.live -> Glyph(Icons.Volume, size = MarkSize, color = symbol)
                else -> Line("#", color = symbol)
            }
        }
        val name = room.directUser?.let { shownName(it, room.name) } ?: room.name
        Title(name, color, strong = selected || bright)
        if (joining) {
            NoteText("Joining", Palette.Dim)
        }
        if (room.muted) {
            Glyph(Icons.BellOff, size = NoteIcon, color = Palette.Dim, label = "Muted")
        }
        val noteColor = when {
            room.live -> Palette.Live
            room.joined -> Palette.TextBright
            else -> Palette.Muted
        }
        NoteText(room.note, noteColor)
    }
}

@Composable
private fun RowScope.Title(text: String, color: Color, strong: Boolean) {
    val style = LocalType.current.body
    Line(
        text,
        Modifier.weight(1f),
        style = if (strong) style.copy(fontWeight = FontWeight.SemiBold) else style,
        color = color,
    )
}

@Composable
private fun NoteText(text: String, color: Color) {
    if (text.isNotEmpty()) {
        Line(text, style = LocalType.current.small, color = color)
    }
}

@Composable
private fun Mark(content: @Composable () -> Unit) {
    Box(Modifier.width(Sizes.AvatarList), contentAlignment = Alignment.Center) { content() }
}

@Composable
private fun RowFrame(
    inset: Dp,
    selected: Boolean,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)? = null,
    content: @Composable RowScope.() -> Unit,
) {
    Row(
        Modifier
            .padding(start = Sizes.Gap + inset, end = Sizes.Gap)
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(if (selected) Palette.Selected else Color.Transparent)
            .combinedClickable(role = Role.Button, onLongClick = onLongClick, onClick = onClick)
            .semantics { this.selected = selected }
            .defaultMinSize(minHeight = Sizes.Row)
            .padding(horizontal = Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
        content = content,
    )
}
