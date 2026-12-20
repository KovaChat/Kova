package dev.alessiodam.kova.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.Presence
import dev.alessiodam.kova.core.ProfileCommand
import dev.alessiodam.kova.rooms.presenceColor
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.SheetForm

private val Presences = listOf(
    Triple(Presence.ONLINE, "Online", null),
    Triple(Presence.IDLE, "Idle", "After 10 min"),
    Triple(Presence.DO_NOT_DISTURB, "Do not disturb", "Mutes alerts"),
    Triple(Presence.OFFLINE, "Invisible", "Appear offline"),
)

@Composable
fun PresenceRows(chosen: Presence, onChoose: (Presence) -> Unit) = Column {
    Presences.forEach { (choice, label, meaning) ->
        RadioRow(
            label,
            chosen == choice,
            { onChoose(choice) },
            detail = meaning,
            color = presenceColor(choice) ?: Palette.Dim,
        )
    }
}

@Composable
fun StatusForm(state: AppState, onClosed: () -> Unit) {
    val own = state.rooms.view.own ?: return
    val status = rememberTextFieldState(own.status.orEmpty())
    var presence by remember { mutableStateOf(own.presence) }
    SheetForm(
        "Set a status",
        "Save",
        { sheet ->
            val command = ProfileCommand.SetPresence(presence, status.trimmed().ifEmpty { null })
            sheet.close { state.client.profile(command) }
        },
        onClosed,
    ) {
        Field(status, "What are you up to?") {
            if (status.text.isNotEmpty()) {
                IconButton(Icons.Close, "Clear", { status.clearText() })
            }
        }
        PresenceRows(presence) { presence = it }
    }
}
