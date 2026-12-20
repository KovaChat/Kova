package dev.alessiodam.kova.spaces

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.ui.Prompt
import dev.alessiodam.kova.ui.SwitchRow

@Composable
fun DeletePrompt(state: AppState, delete: Overlay.Delete, onClose: () -> Unit) {
    var leave by remember { mutableStateOf(true) }
    Prompt(
        "Delete ${delete.name}?",
        "Delete",
        {
            state.client.server(ServerCommand.DeleteChannel(delete.spaceId, delete.id, leave))
            (state.page as? Page.RoomSettings)?.takeIf { it.id == delete.id }?.let { state.page = it.back }
            onClose()
        },
        onClose,
        hint = if (delete.category) {
            "The category and the rooms in it are gone from the space for everyone. People already in those rooms keep them."
        } else {
            "The room is removed from the space for everyone. Its messages stay with the people already in it."
        },
        danger = true,
    ) {
        SwitchRow(
            if (delete.category) "Also leave the category" else "Also leave the room",
            leave,
            { leave = it },
        )
    }
}

@Composable
fun LeaveSpacePrompt(state: AppState, space: Overlay.LeaveSpace, onClose: () -> Unit) {
    var rooms by remember { mutableStateOf(true) }
    Prompt(
        "Leave ${space.name}?",
        "Leave",
        {
            state.client.server(ServerCommand.LeaveServer(space.id, rooms))
            onClose()
        },
        onClose,
        hint = "You can join again later if the space is public or someone invites you.",
        danger = true,
    ) { SwitchRow("Also leave all of its rooms", rooms, { rooms = it }) }
}
