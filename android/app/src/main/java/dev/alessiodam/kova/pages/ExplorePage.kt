package dev.alessiodam.kova.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.ExploreCommand
import dev.alessiodam.kova.core.Network
import dev.alessiodam.kova.core.PublicRoom
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Choices
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SpaceTile
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.SwitchRow
import kotlinx.coroutines.delay

private const val SEARCH_DELAY_MS = 350L
private const val LOAD_AHEAD = 6

@Composable
fun ExplorePage(state: AppState, onBack: () -> Unit) {
    val directory = state.directory
    val search = rememberTextFieldState()
    val server = rememberTextFieldState()
    var spacesOnly by remember { mutableStateOf(false) }
    var inside by remember { mutableStateOf<PublicRoom?>(null) }
    val wantedServer = server.trimmed().ifEmpty { null }
    var network by remember { mutableStateOf<Network?>(null) }
    LaunchedEffect(Unit) { state.client.explore(ExploreCommand.LoadNetworks) }
    LaunchedEffect(search.trimmed(), wantedServer, spacesOnly, network) {
        delay(SEARCH_DELAY_MS)
        directory.search(search.trimmed(), wantedServer, spacesOnly, network?.directoryId)
    }
    val space = inside
    if (space != null) {
        SpacePreview(state, space, wantedServer) { inside = null }
        return
    }
    ListPane("Explore", onBack, top = {
        Column(
            Modifier.padding(Sizes.FieldPadding),
            verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
        ) {
            Field(
                search,
                "Search rooms and spaces",
                keyboard = Keyboards.Search,
                icon = Icons.Search,
            )
            Field(server, "Homeserver, like matrix.org", keyboard = Keyboards.Url)
            SwitchRow("Spaces only", spacesOnly, { spacesOnly = it })
            val networks = directory.networks
            if (networks.isNotEmpty()) {
                val names = listOf("Matrix") + networks.map { it.name }
                Choices(names, networks.indexOf(network) + 1) {
                    network = networks.getOrNull(it - 1)
                }
            }
            network?.let { NetworkSearch(state, it, onBack) }
        }
    }) {
        itemsIndexed(directory.rooms, { _, room -> room.id }) { index, room ->
            if (index >= directory.rooms.size - LOAD_AHEAD) {
                LaunchedEffect(directory.rooms.size) { directory.loadMore() }
            }
            PublicRow(state, room, wantedServer) {
                directory.look(room.id)
                inside = room
            }
        }
        item("end") {
            when {
                directory.loading -> Spinner(Modifier.padding(Sizes.Padding))
                directory.problem != null ->
                    Note(directory.problem.orEmpty(), color = Palette.Error)
                directory.rooms.isEmpty() -> Note("No public rooms or spaces match.")
            }
        }
    }
}

@Composable
private fun SpacePreview(
    state: AppState,
    space: PublicRoom,
    server: String?,
    onBack: () -> Unit,
) {
    val rooms = state.directory.inside
    ListPane(space.name, onBack, detail = members(space), actions = {
        JoinControl(state, space, server)
    }) {
        if (space.topic.isNotEmpty()) {
            item("topic") { Note(space.topic) }
        }
        when {
            rooms == null -> item("wait") { Spinner(Modifier.padding(Sizes.Padding)) }
            rooms.isEmpty() -> item("none") { Note("This space has no rooms you can see.") }
            else -> itemsIndexed(rooms, { _, room -> room.id }) { _, room ->
                PublicRow(state, room, server) {}
            }
        }
    }
}

private fun members(room: PublicRoom): String {
    val count = if (room.members == 1uL) "1 member" else "%,d members".format(room.members.toLong())
    return if (room.isSpace) "Space, $count" else count
}

@Composable
private fun PublicRow(state: AppState, room: PublicRoom, server: String?, onLook: () -> Unit) {
    ListRow(
        room.name,
        detail = listOf(members(room), room.topic).filter { it.isNotEmpty() }.joinToString(". "),
        detailLines = 2,
        onClick = if (room.isSpace) onLook else null,
        leading = {
            if (room.isSpace) {
                SpaceTile(room.name, room.avatar, open = false)
            } else {
                Avatar(room.id, room.avatar, Sizes.AvatarRail)
            }
        },
    ) { JoinControl(state, room, server) }
}

@Composable
private fun JoinControl(state: AppState, room: PublicRoom, server: String?) {
    val address = joinAddress(room, server)
    when {
        state.rooms.find(room.id) != null ->
            Line("Joined", style = LocalType.current.label, color = Palette.Muted)
        address in state.rooms.view.joining ->
            Line("Joining", style = LocalType.current.label, color = Palette.Muted)
        else -> Button(if (room.isSpace) "Join space" else "Join", { state.rooms.joinAddress(address) })
    }
}
