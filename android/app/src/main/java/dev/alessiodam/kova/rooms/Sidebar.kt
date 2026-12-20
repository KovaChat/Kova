package dev.alessiodam.kova.rooms

import dev.alessiodam.kova.core.Channel
import dev.alessiodam.kova.core.ChannelKind
import dev.alessiodam.kova.core.ParentSpace
import dev.alessiodam.kova.core.RoomPlace
import dev.alessiodam.kova.core.RoomSummary

const val UNREAD_DOT = "•"
private const val FAVORITES = "Favorites"
private const val LOW_PRIORITY = "Low priority"

internal fun MutableList<SidebarRow>.addDirect(rooms: List<RoomSummary>, muted: Set<String>) {
    addPlaced(rooms, RoomPlace.FAVOURITE, FAVORITES, muted)
    addPlaced(rooms, RoomPlace.NORMAL, DIRECT_MESSAGES, muted)
    addPlaced(rooms, RoomPlace.LOW_PRIORITY, LOW_PRIORITY, muted)
}

internal fun MutableList<SidebarRow>.addRooms(
    rooms: List<RoomSummary>,
    joined: Set<String>,
    input: NavigationInput,
    unnamed: MutableList<ParentSpace>,
) {
    addPlaced(rooms, RoomPlace.FAVOURITE, FAVORITES, input.muted)
    val loose = mutableListOf<RoomSummary>()
    val parents = LinkedHashMap<String, Triple<ParentSpace, String, MutableList<RoomSummary>>>()
    rooms.filter { it.place == RoomPlace.NORMAL }.forEach { room ->
        val parent = room.parentSpace?.takeIf { it.id !in joined }
        val name = parent?.let { input.spaceNames[it.id] }
        if (parent == null || name == null) {
            if (parent != null && parent.id !in input.spaceNames && unnamed.none { it.id == parent.id }) {
                unnamed.add(parent)
            }
            loose.add(room)
        } else {
            parents.getOrPut(parent.id) { Triple(parent, name, mutableListOf()) }.third.add(room)
        }
    }
    val first = isEmpty()
    addGroup(ROOMS, loose, input.muted)
    if (first && loose.isNotEmpty()) {
        removeAt(0)
    }
    parents.values.sortedBy { it.second.lowercase() }.forEach { (parent, name, members) ->
        add(SidebarRow.Parent(parent, name))
        members.forEach { addRoom(it, 0, input.muted) }
    }
    addPlaced(rooms, RoomPlace.LOW_PRIORITY, LOW_PRIORITY, input.muted)
}

internal fun MutableList<SidebarRow>.addSpace(
    channels: List<Channel>,
    byId: Map<String, RoomSummary>,
    showUnjoined: Boolean,
    muted: Set<String>,
) {
    val joined = channels.mapNotNull { byId[it.id] }
    addPlaced(joined, RoomPlace.FAVOURITE, FAVORITES, muted)
    val firstCategory = channels.indexOfFirst { it.kind == ChannelKind.CATEGORY }
    val loose = if (firstCategory < 0) channels else channels.take(firstCategory)
    for ((title, voice) in listOf("Text" to false, "Voice" to true)) {
        val start = size
        loose.filter { it.isVoice == voice }.forEach { addChannel(it, byId, showUnjoined, muted) }
        if (size > start) {
            add(start, SidebarRow.Header(title))
        }
    }
    channels.drop(loose.size).forEach { channel ->
        if (channel.kind == ChannelKind.CATEGORY) {
            add(SidebarRow.Category(channel.id, channel.name, channel.depth.toInt()))
        } else {
            addChannel(channel, byId, showUnjoined, muted)
        }
    }
    addPlaced(joined, RoomPlace.LOW_PRIORITY, LOW_PRIORITY, muted)
}

private fun MutableList<SidebarRow>.addChannel(
    channel: Channel,
    byId: Map<String, RoomSummary>,
    showUnjoined: Boolean,
    muted: Set<String>,
) {
    val level = (channel.depth.toInt() - 1).coerceAtLeast(0)
    val room = byId[channel.id]
    when {
        room == null -> if (showUnjoined) {
            val row = RoomRow(channel.id, channel.name, voice = channel.isVoice, level = level)
            add(SidebarRow.Room(row))
        }
        room.place != RoomPlace.NORMAL || room.replacedBy in byId -> Unit
        else -> addRoom(room, level, muted)
    }
}

private fun MutableList<SidebarRow>.addPlaced(
    rooms: List<RoomSummary>,
    place: RoomPlace,
    title: String,
    muted: Set<String>,
) = addGroup(title, rooms.filter { !it.invited && it.place == place }, muted)

private fun MutableList<SidebarRow>.addGroup(
    title: String,
    rooms: List<RoomSummary>,
    muted: Set<String>,
) {
    if (rooms.isNotEmpty()) {
        add(SidebarRow.Header(title))
        rooms.forEach { addRoom(it, 0, muted) }
    }
}

private fun MutableList<SidebarRow>.addRoom(room: RoomSummary, level: Int, muted: Set<String>) {
    add(SidebarRow.Room(roomRow(room, room.id in muted).copy(level = level)))
    room.callMembers.forEach { add(SidebarRow.Caller(room.id, it.userId, it.name, it.avatar, level)) }
}

internal fun withoutMuted(rows: List<SidebarRow>): List<SidebarRow> {
    var hiding = false
    val shown = rows.filter { row ->
        when (row) {
            is SidebarRow.Room -> hiding = row.room.muted
            is SidebarRow.Caller -> Unit
            else -> hiding = false
        }
        !hiding
    }
    return shown.filterIndexed { index, row ->
        row !is SidebarRow.Header || shown.getOrNull(index + 1) is SidebarRow.Room
    }
}

internal fun roomRow(room: RoomSummary, muted: Boolean) = RoomRow(
    id = room.id,
    name = room.name,
    direct = room.isDirect,
    joined = !room.invited && !room.knocked,
    unread = room.markedUnread || !muted && room.unreadMessages > 0u,
    mentions = if (muted) 0 else room.unreadMentions.toInt(),
    muted = muted,
    voice = room.isVoice,
    live = room.callMembers.isNotEmpty(),
    note = when {
        room.knocked -> "Asked"
        room.callMembers.isNotEmpty() -> room.callMembers.size.toString()
        !muted && room.unreadMentions > 0u -> "@${room.unreadMentions}"
        !muted && room.unreadMessages > 0u ->
            if (room.unreadIsEstimate) UNREAD_DOT else room.unreadMessages.toString()
        room.markedUnread -> UNREAD_DOT
        else -> ""
    },
    avatar = room.avatar,
    directUser = room.directUser,
)
