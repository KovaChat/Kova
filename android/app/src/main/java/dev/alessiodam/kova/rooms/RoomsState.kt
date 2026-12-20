package dev.alessiodam.kova.rooms

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import dev.alessiodam.kova.core.Connection
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.Presence
import dev.alessiodam.kova.core.RecoveryStatus
import dev.alessiodam.kova.theme.Palette

@Immutable
data class OwnPerson(
    val userId: String,
    val name: String,
    val avatar: MediaRef?,
    val presence: Presence,
    val status: String?,
)

@Immutable
data class Arriving(val address: String, val name: String, val avatar: MediaRef?)

@Immutable
data class RoomsView(
    val navigation: Navigation = Navigation(),
    val place: RailPlace = RailPlace.Direct,
    val openRoom: String? = null,
    val loading: Boolean = false,
    val joining: Set<String> = emptySet(),
    val arriving: List<Arriving> = emptyList(),
    val own: OwnPerson? = null,
    val connection: Connection = Connection.ONLINE,
    val recovery: RecoveryStatus = RecoveryStatus.UNKNOWN,
) {
    val space get() = place.space
    val title get() = navigation.rail.firstOrNull { it.place == place }?.name ?: DIRECT_MESSAGES
}

class RoomsActions(
    val select: (RailPlace) -> Unit,
    val open: (SidebarRow) -> Unit,
    val roomMenu: (RoomRow) -> Unit,
    val callerMenu: (SidebarRow.Caller) -> Unit,
    val spaceMenu: () -> Unit,
    val categoryMenu: (SidebarRow.Category) -> Unit,
    val addSpace: () -> Unit,
    val switcher: () -> Unit,
    val newMessage: () -> Unit,
    val profile: () -> Unit,
    val settings: () -> Unit,
    val download: () -> Unit,
    val dismissVersion: () -> Unit,
)

fun presenceColor(presence: Presence?): Color? = when (presence) {
    Presence.ONLINE -> Palette.Live
    Presence.IDLE -> Palette.Idle
    Presence.DO_NOT_DISTURB -> Palette.Error
    Presence.OFFLINE, null -> null
}

fun ownStatus(own: OwnPerson): String = own.status ?: when (own.presence) {
    Presence.ONLINE -> "Online"
    Presence.IDLE -> "Idle"
    Presence.DO_NOT_DISTURB -> "Do not disturb"
    Presence.OFFLINE -> "Invisible"
}
