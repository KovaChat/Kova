package dev.alessiodam.kova.manage

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.RoomSettings
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.settings.ActionRow
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.ui.ListRow

private const val UPGRADE =
    "The old one closes and stays readable. People follow with one tap, and you can't go back."

@Composable
fun Version(state: AppState, model: ManageModel, settings: RoomSettings) {
    val title = "Version ${settings.version}"
    val newer = settings.newestVersion
    if (newer == null || !model.rights.allows(RoomRights::upgrade)) {
        ListRow(title, detail = "This is how the homeserver handles it. Nothing to do here.")
        return
    }
    ActionRow(
        title,
        "A newer version is available. An upgrade makes a new one and moves people over.",
        "Upgrade",
        {
            state.overlay = Overlay.Confirm(
                "Upgrade ${settings.name}?",
                "Upgrade",
                UPGRADE,
            ) { state.client.room(RoomCommand.Upgrade(model.id, newer)) }
        },
    )
}

@Composable
fun Repairs(state: AppState, model: ManageModel, settings: RoomSettings) {
    val weak = settings.weakLevels
    val closed = settings.closedCalls
    if (weak.isNotEmpty()) {
        ActionRow(
            "Moderators can change roles and encryption ${whereOf(weak, model.space)}.",
            "Only admins should be able to do that.",
            "Fix permissions",
            { model.send(ServerCommand.RepairLevels(weak)) },
        )
    }
    if (closed.isNotEmpty()) {
        ActionRow(
            "Members can't join calls ${whereOf(closed, model.space)}.",
            "On this homeserver an admin has to allow it.",
            "Allow calls",
            { model.send(ServerCommand.AllowCalls(closed)) },
        )
    }
}

private fun whereOf(rooms: List<String>, space: Boolean) = when {
    !space -> "here"
    rooms.size == 1 -> "in 1 room"
    else -> "in ${rooms.size} rooms"
}
