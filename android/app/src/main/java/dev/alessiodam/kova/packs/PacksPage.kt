package dev.alessiodam.kova.packs

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.EmojiCommand
import dev.alessiodam.kova.core.ManagedPack
import dev.alessiodam.kova.core.PackRef
import dev.alessiodam.kova.core.PackRoom
import dev.alessiodam.kova.settings.SettingsPage
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.SheetForm
import dev.alessiodam.kova.ui.SlidingPane
import dev.alessiodam.kova.ui.Text

fun packName(pack: ManagedPack) = pack.name ?: when (pack.pack) {
    PackRef.Personal -> "Your emoji"
    is PackRef.Room -> "Emoji pack"
}

fun audience(pack: ManagedPack) = when {
    pack.pack == PackRef.Personal -> "Only you, in every room"
    else -> "For everyone in ${pack.roomName ?: "its room"}"
}

@Composable
fun PacksPage(state: AppState, roomId: String?, back: () -> Unit) {
    val model = state.packs
    var open by remember { mutableStateOf<PackRef?>(null) }
    var last by remember { mutableStateOf<PackRef?>(null) }
    open?.let { last = it }
    LaunchedEffect(roomId) { model.load(roomId) }
    val close = { open = null }
    SlidingPane(
        open != null,
        close,
        below = { PackList(state, roomId, back) { open = it } },
    ) {
        val pack = model.library?.packs?.firstOrNull { it.pack == last }
        if (pack == null) {
            SettingsPage("Emoji pack", null, close) { Note("This pack is gone.") }
        } else {
            key(pack.pack) { PackPage(state, pack, close) }
        }
    }
}

@Composable
private fun PackList(
    state: AppState,
    roomId: String?,
    back: () -> Unit,
    onOpen: (PackRef) -> Unit,
) {
    var creating by remember { mutableStateOf(false) }
    val library = state.packs.library
    val space = roomId != null && state.rooms.room(roomId)?.isSpace == true
    val hint = if (roomId == null) {
        "Your emoji packs, synced to your account so every device shows the same ones."
    } else {
        "Emoji packs of this ${if (space) "space" else "room"}. Everyone here can use them."
    }
    SettingsPage("Emoji", hint, back) {
        if (library == null) {
            Note("Loading emoji packs")
            return@SettingsPage
        }
        if (library.packs.isEmpty()) {
            Note("No emoji packs here yet.")
        }
        library.packs.forEach { pack ->
            val count = pack.entries.size
            val room = pack.roomName.takeIf { roomId == null }
            ListRow(
                packName(pack),
                detail = if (room == null) "$count emoji" else "$count in $room",
                onClick = { onOpen(pack.pack) },
                leading = { PackPicture(pack) },
            )
        }
        if (library.rooms.isNotEmpty()) {
            ListRow(
                "New pack",
                onClick = { creating = true },
                leading = {
                    Box(Modifier.size(Sizes.AvatarTimeline), contentAlignment = Alignment.Center) {
                        Glyph(Icons.Add)
                    }
                },
            )
        }
    }
    if (creating && library != null) {
        NewPackSheet(state, library.rooms) { creating = false }
    }
}

@Composable
private fun NewPackSheet(state: AppState, rooms: List<PackRoom>, onClosed: () -> Unit) {
    val name = rememberTextFieldState()
    var room by remember { mutableStateOf(rooms.singleOrNull()?.roomId) }
    SheetForm(
        "New pack",
        "Create",
        { sheet ->
            room?.let { id ->
                val command = EmojiCommand.CreatePack(id, name.trimmed(), null)
                sheet.close { state.client.emoji(command) }
            }
        },
        onClosed,
        enabled = room != null && name.trimmed().isNotEmpty(),
    ) {
        Field(name, "Pack name")
        Text(
            "Who can use it? Everyone in the room or space you pick.",
            style = LocalType.current.label,
            color = Palette.Muted,
        )
        Column {
            rooms.forEach { RadioRow(it.name, room == it.roomId, { room = it.roomId }) }
        }
    }
}

@Composable
fun PackPicture(pack: ManagedPack, size: Dp = Sizes.AvatarTimeline, modifier: Modifier = Modifier) = Avatar(
    packName(pack),
    pack.avatar ?: pack.entries.firstOrNull()?.emoji?.media,
    size,
    modifier,
    Shapes.Small,
)
