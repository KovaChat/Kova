package dev.alessiodam.kova.members

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.Presence
import dev.alessiodam.kova.core.PresenceInfo
import dev.alessiodam.kova.core.UserCard
import dev.alessiodam.kova.rooms.presenceColor
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.avatarShape
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Separator
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.Tab
import dev.alessiodam.kova.ui.Text
import java.time.Instant
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

private const val MINUTE_MS = 60_000L
private const val HOUR_MS = 60 * MINUTE_MS
private const val DAY_MS = 24 * HOUR_MS
private const val ABOUT_SEPARATOR = " · "
private val BannerOverlap = 28.dp
private val LabelWidth = 116.dp
private val ChipIcon = 16.dp
private val RoomsHeight = 168.dp
private val DateFormat = DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)

class ProfileRow(
    val icon: Icon,
    val label: String,
    val danger: Boolean = false,
    val steps: Boolean = false,
    val onClick: () -> Unit,
)

@Composable
fun ProfileSheet(
    userId: String,
    name: String,
    nickname: String?,
    avatar: MediaRef?,
    card: UserCard?,
    presence: PresenceInfo?,
    inSpace: Boolean,
    time: (ZonedDateTime) -> String,
    rows: List<ProfileRow>,
    onCopy: () -> Unit,
    onRoom: (String) -> Unit,
    onClosed: () -> Unit,
    onEdit: (() -> Unit)? = null,
    onPicture: ((MediaRef) -> Unit)? = null,
) {
    val banner = card?.banner
    Sheet(
        onClosed,
        glow = Palette.sender(userId),
        header = banner?.let { { Banner(it, shape = RectangleShape) } },
    ) { sheet ->
        val picture = card?.let { it.roomAvatar ?: it.avatar } ?: avatar
        Column(
            Modifier.padding(horizontal = Sizes.Gap),
            verticalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        ) {
            Column {
                Row(
                    (if (banner == null) Modifier else Modifier.pullUp(BannerOverlap)).fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
                    verticalAlignment = if (banner == null) Alignment.Bottom else Alignment.Top,
                ) {
                    val open = picture?.takeIf { onPicture != null }
                    Avatar(
                        userId,
                        picture,
                        Sizes.AvatarCard,
                        if (open == null) {
                            Modifier
                        } else {
                            Modifier
                                .clip(avatarShape())
                                .clickable(onClickLabel = "View picture") { sheet.close { onPicture?.invoke(open) } }
                        },
                        presence = presenceColor(presence?.presence),
                        around = Palette.Surface,
                    )
                    presence?.status?.let {
                        Text(
                            it,
                            Modifier
                                .weight(1f, fill = false)
                                .padding(top = if (banner == null) 0.dp else BannerOverlap + Sizes.Gap)
                                .background(Palette.Selected, Shapes.Bubble)
                                .padding(horizontal = Sizes.FieldPadding, vertical = Sizes.Gap),
                        )
                    }
                    onEdit?.let { edit ->
                        Spacer(Modifier.weight(1f))
                        IconButton(
                            Icons.Edit,
                            "Edit profile",
                            { sheet.close(edit) },
                            Modifier
                                .align(Alignment.Top)
                                .background(Palette.Selected, CircleShape),
                        )
                    }
                }
            }
            Identity(userId, card?.name ?: name, nickname, card?.pronouns, presence, onCopy)
            card?.let {
                Chips(it, time)
                Details(it, inSpace)
            }
            card?.let { InCommon(userId, it) { room -> sheet.close { onRoom(room) } } }
        }
        Separator(Modifier.padding(vertical = Sizes.Gap))
        rows.forEach { row ->
            val leave = if (row.steps) sheet.step else sheet.close
            MenuRow(row.icon, row.label, { leave(row.onClick) }, danger = row.danger)
        }
    }
}

@Composable
private fun Modifier.pullUp(by: Dp) = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    val pixels = by.roundToPx()
    layout(placeable.width, placeable.height - pixels) { placeable.place(0, -pixels) }
}

@Composable
private fun Identity(
    userId: String,
    name: String,
    nickname: String?,
    pronouns: String?,
    presence: PresenceInfo?,
    onCopy: () -> Unit,
) {
    val about = listOfNotNull(pronouns, presence?.let { presenceLabel(it) })
    Column {
        Line(nickname ?: name, style = LocalType.current.title)
        if (nickname != null) {
            Line(name, style = LocalType.current.label)
        }
        UserId(userId, onCopy)
        if (about.isNotEmpty()) {
            Text(about.joinToString(ABOUT_SEPARATOR), style = LocalType.current.label)
        }
    }
}

@Composable
private fun UserId(userId: String, onCopy: () -> Unit) {
    var copied by remember(userId) { mutableStateOf(false) }
    Row(
        Modifier
            .clip(Shapes.Small)
            .clickable(onClickLabel = "Copy user ID") {
                onCopy()
                copied = true
            }
            .padding(vertical = Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(userId, Modifier.weight(1f, fill = false), LocalType.current.label, Palette.Muted, lines = 2)
        Glyph(
            if (copied) Icons.Check else Icons.Copy,
            size = ChipIcon,
            color = if (copied) Palette.Live else Palette.TextSecondary,
            label = if (copied) "Copied" else null,
        )
    }
}

@Composable
private fun Chips(card: UserCard, time: (ZonedDateTime) -> String) {
    val role = card.powerLevel?.let { card.customRole ?: roleName(it, null) }
    val local = localTime(card.timeZone)?.let(time)
    if (role == null && local == null) {
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
        role?.let { Chip(Icons.ShieldAccount, "Role", it, Modifier.weight(1f, fill = false)) }
        local?.let { Chip(Icons.Clock, "Local time", it) }
    }
}

@Composable
private fun Chip(icon: Icon, label: String, value: String, modifier: Modifier = Modifier) {
    Row(
        modifier
            .background(Palette.Field, CircleShape)
            .padding(horizontal = Sizes.Gap, vertical = Sizes.Gap / 2)
            .semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(icon, size = ChipIcon, label = label)
        Line(value, style = LocalType.current.label)
    }
}

@Composable
private fun Details(card: UserCard, inSpace: Boolean) {
    card.roomName?.let { Detail(if (inSpace) "Space nickname" else "Room nickname", it) }
    card.memberSinceMs?.let {
        val since = Instant.ofEpochMilli(it.toLong()).atZone(ZoneId.systemDefault())
        Detail("Member since", DateFormat.format(since))
    }
}

private enum class Mutual(val label: String) { Rooms("Rooms"), Spaces("Spaces"), Direct("DMs") }

@Composable
private fun InCommon(userId: String, card: UserCard, onRoom: (String) -> Unit) {
    var open by remember(userId) { mutableStateOf<Mutual?>(null) }
    val rooms = card.mutualRooms.orEmpty()
    val counts = mapOf(
        Mutual.Rooms to rooms.size,
        Mutual.Spaces to card.mutualServers.size,
        Mutual.Direct to card.mutualDirect.size,
    ).filterValues { it > 0 }
    if (counts.isEmpty()) {
        return
    }
    Column {
        Row(
            Modifier
                .fillMaxWidth()
                .height(Sizes.Row)
                .drawBehind {
                    drawRect(Palette.Line, Offset(0f, size.height - Sizes.Line.toPx()))
                },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "In common",
                Modifier.padding(end = Sizes.Gap),
                style = LocalType.current.small,
                color = Palette.Muted,
            )
            counts.forEach { (kind, count) ->
                Tab("${kind.label} $count", open == kind) { open = kind.takeIf { open != kind } }
            }
        }
        LazyColumn(Modifier.heightIn(max = RoomsHeight)) {
            when (open) {
                Mutual.Rooms -> items(rooms) { room ->
                    ListRow(
                        room.name,
                        onClick = { onRoom(room.id) },
                        leading = { Avatar(room.id, room.avatar, Sizes.AvatarList) },
                    )
                }
                Mutual.Spaces -> items(card.mutualServers) { ListRow(it) }
                Mutual.Direct -> items(card.mutualDirect) { ListRow(it) }
                null -> Unit
            }
        }
    }
}

@Composable
private fun Detail(label: String, value: String) {
    Row(Modifier.fillMaxWidth()) {
        Text(label, Modifier.width(LabelWidth), LocalType.current.label, Palette.Muted)
        Text(value, style = LocalType.current.label, color = Palette.Text)
    }
}

private fun localTime(zone: String?): ZonedDateTime? = zone?.let { given ->
    runCatching { ZonedDateTime.now(ZoneId.of(given)) }.getOrNull()
}

fun presenceLabel(info: PresenceInfo, nowMs: Long = System.currentTimeMillis()): String =
    when (info.presence) {
        Presence.ONLINE -> "Online"
        Presence.IDLE -> "Idle"
        Presence.DO_NOT_DISTURB -> "Do not disturb"
        Presence.OFFLINE -> info.lastActiveMs
            ?.let { "Offline, last active ${ago(it.toLong(), nowMs)}" }
            ?: "Offline"
    }

fun ago(thenMs: Long, nowMs: Long): String {
    val elapsed = (nowMs - thenMs).coerceAtLeast(0)
    val (count, unit) = when {
        elapsed < MINUTE_MS -> return "just now"
        elapsed < HOUR_MS -> elapsed / MINUTE_MS to "minute"
        elapsed < DAY_MS -> elapsed / HOUR_MS to "hour"
        else -> elapsed / DAY_MS to "day"
    }
    return "$count $unit${if (count == 1L) "" else "s"} ago"
}
