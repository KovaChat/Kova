package dev.alessiodam.kova.calls

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.Sheet

private const val MOST_FACES = 6

fun AppState.joinCall(roomId: String) {
    if (isInCallElsewhere(rooms.room(roomId), people.userId, call.state?.roomId)) {
        overlay = Overlay.JoinCall(roomId)
    } else {
        client.joinCall(roomId)
    }
}

fun isInCallElsewhere(room: RoomSummary?, userId: String, callHere: String?) =
    room != null && room.id != callHere && room.callMembers.any { it.userId == userId }

@Composable
fun JoinSheet(state: AppState, roomId: String, onClosed: () -> Unit) {
    val own = state.people.userId
    val people = state.rooms.room(roomId)?.callMembers.orEmpty().sortedBy { it.userId == own }
    val device = state.call.elsewhere?.takeIf { it.roomId == roomId }?.device ?: "the other device"
    Sheet(onClosed, title = state.placeName(roomId)) { sheet ->
        Row(
            Modifier.padding(horizontal = Sizes.FieldPadding),
            horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        ) {
            people.take(MOST_FACES).forEach { Avatar(it.userId, it.avatar, Sizes.AvatarList) }
        }
        Note(
            "In the call: " + people.joinToString {
                if (it.userId == own) "you" else state.people.name(it.userId, it.name)
            },
            Modifier.padding(bottom = Sizes.Gap),
        )
        MenuRow(
            Icons.Phone,
            "Move here",
            { sheet.close { state.client.moveCall(roomId) } },
            detail = "The call moves over from $device.",
        )
        MenuRow(
            Icons.Add,
            "Use both",
            { sheet.close { state.client.joinCallBeside(roomId) } },
            detail = "This device starts with microphone and sound off.",
        )
    }
}
