package dev.alessiodam.kova.spaces

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.compose.rememberPicturePicker
import dev.alessiodam.kova.core.ChannelKind
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.PictureTile
import dev.alessiodam.kova.ui.SheetForm
import dev.alessiodam.kova.ui.SwitchRow

class CreateTarget(val spaceId: String?, val parent: String?, val kind: ChannelKind)

@Composable
fun CreateForm(
    state: AppState,
    target: CreateTarget?,
    onCreate: (ServerCommand) -> Unit,
    onClosed: () -> Unit,
) {
    val name = rememberTextFieldState()
    val topic = rememberTextFieldState()
    var public by remember { mutableStateOf(false) }
    var voice by remember { mutableStateOf(false) }
    var encrypted by remember { mutableStateOf(target != null && target.spaceId == null) }
    var picture by remember { mutableStateOf<String?>(null) }
    val pick = rememberPicturePicker(state) { picture = it }
    val advanced = state.advanced
    DisposableEffect(Unit) { onDispose { state.advanced = null } }
    val place = target?.spaceId?.let(state::placeName)
    val (title, hint) = when (target?.kind) {
        null -> "Create a space" to
            "A space groups rooms together. It starts with a general room."
        ChannelKind.CATEGORY -> "Create a category in $place" to "Categories group rooms in the sidebar."
        ChannelKind.ROOM -> if (place == null) {
            "Create a room" to
                "Only people you invite can join. Encryption can be turned on later, but never turned off."
        } else {
            "Create a room in $place" to
                "Encryption can be turned on later, but never turned off."
        }
    }
    SheetForm(
        title,
        "Create",
        { sheet ->
            val command = if (target == null) {
                ServerCommand.CreateServer(name.trimmed(), picture, public)
            } else if (target.spaceId == null) {
                ServerCommand.CreateRoom(
                    name.trimmed(),
                    topic.trimmed(),
                    encrypted,
                    voice,
                    advanced?.version,
                    advanced?.users.orEmpty(),
                )
            } else {
                ServerCommand.CreateChannel(
                    target.spaceId,
                    target.parent,
                    name.trimmed(),
                    topic.trimmed(),
                    target.kind,
                    encrypted,
                    voice,
                    advanced?.version,
                    advanced?.users.orEmpty(),
                )
            }
            sheet.close { onCreate(command) }
        },
        onClosed,
        hint = hint,
        enabled = name.trimmed().isNotEmpty() && advanced?.problem == null,
        error = advanced?.problem,
    ) {
        when (target?.kind) {
            null -> {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    PictureTile(picture, "Choose a picture", pick)
                    Field(name, "Space name", Modifier.weight(1f))
                }
                SwitchRow("Public, anyone can join", public, { public = it })
            }
            ChannelKind.CATEGORY -> Field(name, "Category name")
            ChannelKind.ROOM -> {
                Field(name, "Room name")
                Field(topic, "What this room is about")
                SwitchRow("Voice room", voice, { voice = it })
                SwitchRow("Encrypt messages", encrypted, { encrypted = it })
                if (advanced == null) {
                    ListRow(
                        "Advanced",
                        detail = "Room version",
                        onClick = { state.client.room(RoomCommand.LoadVersions) },
                    ) { Glyph(Icons.ChevronDown, color = Palette.Muted) }
                } else {
                    AdvancedFields(advanced)
                }
            }
        }
    }
}
