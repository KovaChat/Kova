package dev.alessiodam.kova.rooms

import androidx.compose.runtime.Immutable
import dev.alessiodam.kova.core.Channel
import dev.alessiodam.kova.core.ChannelKind
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.ParentSpace
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.core.SpaceSummary
import dev.alessiodam.kova.transfers.MY_DEVICES

const val DIRECT_MESSAGES = "Direct messages"
const val ROOMS = "Rooms"

@Immutable
sealed interface RailPlace {
    val space: String? get() = null

    data object Direct : RailPlace

    data object Rooms : RailPlace

    data class Space(override val space: String) : RailPlace
}

@Immutable
data class RailItem(
    val place: RailPlace,
    val name: String,
    val avatar: MediaRef?,
    val unread: Boolean,
    val mentions: Int,
)

@Immutable
data class RoomRow(
    val id: String,
    val name: String,
    val direct: Boolean = false,
    val joined: Boolean = false,
    val unread: Boolean = false,
    val mentions: Int = 0,
    val muted: Boolean = false,
    val voice: Boolean = false,
    val live: Boolean = false,
    val note: String = "",
    val avatar: MediaRef? = null,
    val directUser: String? = null,
    val level: Int = 0,
)

@Immutable
sealed interface SidebarRow {
    val key: String

    data object Inbox : SidebarRow {
        override val key = "inbox"
    }

    data class MyDevices(val unread: Boolean) : SidebarRow {
        override val key get() = MY_DEVICES
    }

    data class Invites(val count: Int) : SidebarRow {
        override val key get() = "invites"
    }

    data class Header(val title: String) : SidebarRow {
        override val key get() = "header $title"
    }

    data class Category(val id: String, val name: String, val depth: Int) : SidebarRow {
        override val key get() = "category $id"
    }

    data class Parent(val space: ParentSpace, val name: String) : SidebarRow {
        override val key get() = "parent ${space.id}"
    }

    data class Room(val room: RoomRow) : SidebarRow {
        override val key get() = room.id
    }

    data class Caller(
        val roomId: String,
        val userId: String,
        val name: String,
        val avatar: MediaRef?,
        val level: Int,
    ) : SidebarRow {
        override val key get() = "$roomId $userId"
    }
}

@Immutable
data class InviteRow(val room: RoomRow, val kind: String, val inviter: String?)

@Immutable
data class Navigation(
    val rail: List<RailItem> = emptyList(),
    val sidebar: List<SidebarRow> = emptyList(),
    val invites: List<InviteRow> = emptyList(),
    val joinHint: Boolean = false,
    val unnamed: List<ParentSpace> = emptyList(),
)

class NavigationInput(
    val rooms: List<RoomSummary>,
    val spaces: List<SpaceSummary>,
    val channels: List<Channel> = emptyList(),
    val place: RailPlace = RailPlace.Direct,
    val showUnjoined: Boolean = true,
    val hideMuted: Boolean = false,
    val muted: Set<String> = emptySet(),
    val spaceNames: Map<String, String?> = emptyMap(),
    val offeredByDevice: Boolean = false,
)

fun navigation(input: NavigationInput): Navigation {
    val byId = input.rooms.associateBy { it.id }
    val spaces = withCategoryRooms(input.spaces, input.rooms)
    val home = homeRooms(input.rooms, byId, spaces)
    val (people, loose) = home.partition { it.invited || it.isDirect }
    val rail = buildList(spaces.size + 2) {
        val direct = railItem(RailPlace.Direct, DIRECT_MESSAGES, null, people, input.muted)
        add(direct.copy(unread = direct.unread || input.offeredByDevice))
        if (loose.isNotEmpty()) {
            add(railItem(RailPlace.Rooms, ROOMS, null, loose, input.muted))
        }
        spaces.forEach { space ->
            val members = space.rooms.mapNotNull(byId::get)
            add(railItem(RailPlace.Space(space.id), space.name, space.avatar, members, input.muted))
        }
    }
    val invites = input.rooms.filter { it.invited }
        .map { InviteRow(roomRow(it, it.id in input.muted), inviteKind(it), it.invitedBy) }
        .sortedByDescending { it.room.direct }
    val rows = input.channels.filter { it.kind == ChannelKind.ROOM }
    val hint = input.place.space != null && rows.isNotEmpty() && rows.none { it.id in byId }
    val unnamed = mutableListOf<ParentSpace>()
    val sidebar = when (input.place) {
        RailPlace.Direct -> buildList {
            if (input.rooms.isNotEmpty()) {
                add(SidebarRow.Inbox)
            }
            add(SidebarRow.MyDevices(input.offeredByDevice))
            if (invites.isNotEmpty()) {
                add(SidebarRow.Invites(invites.size))
            }
            addDirect(people, input.muted)
        }
        RailPlace.Rooms -> buildList {
            addRooms(loose, joinedSpaces(input.rooms, spaces), input, unnamed)
        }
        is RailPlace.Space -> buildList {
            addSpace(input.channels, byId, input.showUnjoined || hint, input.muted)
        }
    }
    return Navigation(
        rail,
        if (input.hideMuted) withoutMuted(sidebar) else sidebar,
        invites,
        hint,
        unnamed,
    )
}

private fun inviteKind(room: RoomSummary) = when {
    room.isDirect -> "Direct message"
    room.isSpace -> "Space"
    else -> "Room"
}

private fun joinedSpaces(rooms: List<RoomSummary>, spaces: List<SpaceSummary>): Set<String> =
    spaces.mapTo(HashSet()) { it.id }.apply {
        rooms.forEach { room ->
            if (room.isSpace && !room.invited) {
                add(room.id)
            }
        }
    }

private fun withCategoryRooms(
    spaces: List<SpaceSummary>,
    rooms: List<RoomSummary>,
): List<SpaceSummary> {
    val owners = HashMap<String, Int>()
    spaces.forEachIndexed { index, space -> space.rooms.forEach { owners[it] = index } }
    val adopted = HashMap<Int, MutableList<String>>()
    rooms.forEach { room ->
        val owner = room.parentSpace?.let { owners[it.id] }
        if (owner != null && !room.invited && !room.isSpace && room.id !in owners) {
            adopted.getOrPut(owner, ::mutableListOf).add(room.id)
        }
    }
    return spaces.mapIndexed { index, space ->
        adopted[index]?.let { space.copy(rooms = space.rooms + it) } ?: space
    }
}

private fun homeRooms(
    rooms: List<RoomSummary>,
    byId: Map<String, RoomSummary>,
    spaces: List<SpaceSummary>,
): List<RoomSummary> {
    val inSpaces = spaces.flatMapTo(HashSet()) { it.rooms }
    return rooms.filter { room ->
        val successor = room.replacedBy?.let(byId::get)
        val replaced = successor != null && !successor.invited && !successor.knocked
        !replaced && (room.invited || !room.isSpace && (room.isDirect || room.id !in inSpaces))
    }
}

private fun railItem(
    place: RailPlace,
    name: String,
    avatar: MediaRef?,
    rooms: List<RoomSummary>,
    muted: Set<String>,
): RailItem {
    val audible = rooms.filter { it.id !in muted }
    return RailItem(
        place,
        name,
        avatar,
        unread = audible.any { it.markedUnread || it.unreadMessages > 0u },
        mentions = audible.sumOf { room ->
            val own = room.unreadMentions
            (if (room.isDirect) maxOf(own, room.unreadMessages) else own).toInt()
        },
    )
}
