package dev.alessiodam.kova.state

import dev.alessiodam.kova.chat.RowBuilder
import dev.alessiodam.kova.chat.localPart
import dev.alessiodam.kova.chat.text.TextPreparer
import dev.alessiodam.kova.compose.Completer
import dev.alessiodam.kova.compose.ComposerModel
import dev.alessiodam.kova.compose.decideIn
import dev.alessiodam.kova.core.LinkTarget
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.parseLink
import dev.alessiodam.kova.rooms.RailPlace
import dev.alessiodam.kova.rooms.SidebarRow
import dev.alessiodam.kova.runCommand
import dev.alessiodam.kova.transfers.MY_DEVICES

fun AppState.open(row: SidebarRow) {
    when (row) {
        is SidebarRow.Room -> openRoom(row.room.id)
        is SidebarRow.Caller -> openRoom(row.roomId)
        SidebarRow.Inbox -> page = Page.Inbox
        is SidebarRow.MyDevices -> openDevices()
        is SidebarRow.Invites -> page = Page.Invites
        is SidebarRow.Parent ->
            join("https://matrix.to/#/${row.space.id}?" + row.space.via.joinToString("&") { "via=$it" })
        is SidebarRow.Header, is SidebarRow.Category -> Unit
    }
}

fun AppState.join(address: String): Boolean {
    val wanted = address.trim()
    if (wanted.startsWith('@')) {
        client.changeMembership(MembershipChange.StartDirect(wanted))
        return true
    }
    val target = parseLink(wanted) as? LinkTarget.Room
    if (target == null && !wanted.startsWith('#') && !wanted.startsWith('!')) {
        return false
    }
    rooms.joinAddress(wanted)
    return true
}

fun AppState.lookAt(address: String): Boolean {
    val target = parseLink(address)
    val plain = address.startsWith('#') || address.startsWith('!')
    when {
        target != null -> openLink(address)
        plain -> openAddress(address, address)
        else -> return false
    }
    return true
}

fun AppState.openLink(url: String) {
    when (val target = parseLink(url)) {
        is LinkTarget.User -> openProfile(target.value, localPart(target.value), null)
        is LinkTarget.Room -> openAddress(target.address, url)
        is LinkTarget.Message -> {
            val known = rooms.find(target.address)
            if (known == null) openAddress(target.address, url) else jumpTo(known, target.eventId)
        }
        null -> openBrowser(url)
    }
}

fun AppState.openAddress(address: String, url: String) {
    val known = rooms.find(address)
    if (known == null) {
        card = null
        overlay = Overlay.RoomCard(url)
        client.room(RoomCommand.Preview(url))
    } else {
        openWhenJoined(known)
    }
}

fun AppState.jumpTo(roomId: String, eventId: String) {
    openWhenJoined(roomId)
    chatOf(roomId)?.let { open ->
        open.show(null)
        open.main.jumpTo(eventId)
    }
}

fun AppState.openRoom(id: String) {
    val room = rooms.room(id)
    if (room == null || room.invited) {
        pendingOpen = id
        rooms.join(id)
        return
    }
    if (room.knocked || chat?.room?.id == id) {
        return
    }
    putAway()
    val clock = clock
    chat = ChatModel(client, room, ::composer) { reveal ->
        RowBuilder(
            clock,
            TextPreparer(type.mono, people.nicknames),
            reveal,
            people.nicknames,
        )
    }
    rooms.update { it.copy(openRoom = id) }
    emoji.setRoom(id)
    client.openRoom(id)
    client.loadMembers(id)
}

val AppState.devicesOpen get() = rooms.view.openRoom == MY_DEVICES

fun AppState.openDevices() {
    if (chat != null) {
        closeRoom()
    }
    page = null
    rooms.update { it.copy(openRoom = MY_DEVICES) }
}

fun AppState.closeRoom() {
    putAway()
    chat = null
    rooms.update { it.copy(openRoom = null) }
    client.closeRoom()
}

fun AppState.reopenRoom() {
    chat?.let { open ->
        closeRoom()
        openRoom(open.room.id)
    }
}

private fun AppState.putAway() {
    chat?.storeDrafts()
    chat?.discardVoice()
    files.close()
}

fun AppState.switchAccount(id: String) {
    if (chat != null) {
        closeRoom()
    }
    page = null
    client.switchAccount(id)
}

fun AppState.openWhenJoined(id: String) {
    val room = rooms.room(id)
    if (room != null && !room.invited) {
        pendingOpen = null
        if (room.isSpace) rooms.select(RailPlace.Space(id)) else openRoom(id)
    } else {
        pendingOpen = id
    }
}

private fun AppState.composer(roomId: String, rootId: String?) =
    ComposerModel(
        context,
        scope,
        toasts,
        client,
        roomId,
        rootId,
        Completer(
            people,
            rooms,
            emoji,
            { chat?.members?.suggestable().orEmpty() },
            { rooms.rights(roomId) },
            { chat?.members?.suggest(it, people.nicknames) },
        ),
        ::decideIn,
    ) { action, model ->
        chat?.let { runCommand(action, it.room, rootId, model) }
    }
