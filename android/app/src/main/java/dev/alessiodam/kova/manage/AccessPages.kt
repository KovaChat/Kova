package dev.alessiodam.kova.manage

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.Channel
import dev.alessiodam.kova.core.ChannelKind
import dev.alessiodam.kova.core.Place
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.ServerAccess
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.settings.ActionRow
import dev.alessiodam.kova.settings.Fact
import dev.alessiodam.kova.settings.Group
import dev.alessiodam.kova.settings.SaveField
import dev.alessiodam.kova.settings.SettingsPage
import dev.alessiodam.kova.spaces.CreateTarget
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SwitchRow

private const val DEEPEST_INDENT = 3
private val Indent = 12.dp

@Composable
fun AddressesPage(state: AppState, model: ManageModel, back: () -> Unit) {
    val what = if (model.space) "space" else "room"
    val client = state.client
    SettingsPage(
        "Addresses",
        "People use an address like #general:example.org to find this $what.",
        back,
    ) {
        val addresses = model.addresses
        if (addresses == null) {
            Note("Loading the addresses.")
            return@SettingsPage
        }
        val editable = model.rights.allows(RoomRights::setAddresses)
        val others = addresses.other.filter { it != addresses.main }
        if (addresses.main == null && others.isEmpty()) {
            Note("No address yet. Without one, people join by invite or link.")
        }
        val remove = { address: String ->
            client.room(RoomCommand.RemoveAddress(model.id, address))
        }
        addresses.main?.let { main ->
            ListRow(main, detail = "Main address") {
                if (editable) {
                    IconButton(Icons.Close, "Remove $main", { remove(main) })
                }
            }
        }
        others.forEach { address ->
            ListRow(address) {
                if (editable) {
                    Button("Make main", {
                        client.room(RoomCommand.SetMainAddress(model.id, address))
                    }, kind = ButtonKind.Quiet)
                    IconButton(Icons.Close, "Remove $address", { remove(address) })
                }
            }
        }
        if (editable) {
            SaveField("general", { typed ->
                val name = typed.trimStart('#').substringBefore(':')
                if (name.isNotEmpty()) client.room(RoomCommand.AddAddress(model.id, name))
            }, accept = "Add address", keyboard = Keyboards.Url)
        }
        if (editable) {
            SwitchRow(
                "Show in the room directory of your homeserver",
                addresses.listed,
                { client.room(RoomCommand.SetListed(model.id, it)) },
            )
        } else {
            Fact("Room directory of your homeserver", if (addresses.listed) "Listed" else "Not listed")
        }
    }
}

@Composable
fun HomeserversPage(state: AppState, model: ManageModel, back: () -> Unit) {
    val input = rememberTextFieldState()
    val what = if (model.space) "space" else "room"
    val editable = model.rights.allows(RoomRights::setServerAccess)
    val own = state.rooms.view.own?.userId.orEmpty().substringAfter(':')
    SettingsPage("Homeservers", "Which homeservers can take part in this $what.", back) {
        val access = model.access
        if (access == null) {
            Note("Loading the list.")
            return@SettingsPage
        }
        val save = { next: ServerAccess ->
            state.client.room(RoomCommand.SetServerAccess(model.id, next))
        }
        Servers("Blocked homeservers", access.denied, "No homeserver is blocked.", { editable }) {
            save(access.without(it, false))
        }
        Servers(
            "Allowed homeservers",
            if (access.forEveryone()) emptyList() else access.allowed,
            "Every homeserver that is not blocked.",
            { editable && (it != own || access.allowed.size == 1) },
        ) { save(access.without(it, true)) }
        if (editable) {
            val add = { allow: Boolean ->
                val next = access.with(input.trimmed(), allow, own)
                if (next == null) {
                    state.toasts.error("Enter a homeserver, like example.org or *.example.org.")
                } else {
                    save(next)
                    input.clearText()
                }
            }
            Group("Add a homeserver") {
                Field(input, "example.org or *.example.org", keyboard = Keyboards.Url)
                ActionRow("Block it", "It can't take part here.", "Block", { add(false) })
                ActionRow(
                    "Allow only listed homeservers",
                    "Everyone else is shut out. Your own homeserver stays on the list.",
                    "Allow only",
                    { add(true) },
                )
            }
        }
        Group("More") {
            if (editable) {
                SwitchRow(
                    "Allow homeservers that only have an IP address",
                    access.allowIpAddresses,
                    { save(access.copy(allowIpAddresses = it)) },
                )
            } else {
                Fact(
                    "Homeservers that only have an IP address",
                    if (access.allowIpAddresses) "Allowed" else "Not allowed",
                )
            }
        }
    }
}

@Composable
fun PolicyServerPage(state: AppState, model: ManageModel, back: () -> Unit) = SettingsPage(
    "Policy server",
    "It checks each new message for spam and abuse, so it sees every message of this room.",
    back,
) {
    val policy = model.policy
    val editable = model.rights.allows(RoomRights::setPolicyServer)
    val set = { server: String? -> state.client.room(RoomCommand.SetPolicyServer(model.id, server)) }
    if (policy == null) {
        Note("Loading the policy server.")
    } else if (policy.server != null) {
        ListRow(policy.server) {
            if (editable) {
                IconButton(Icons.Close, "Remove", { set(null) })
            }
        }
    } else {
        Note("This room has no policy server.")
        if (editable && state.features.policyServers) {
            SaveField("example.org", set, accept = "Use", keyboard = Keyboards.Url)
            Note("An account of that server has to be in this room first.")
        }
    }
}

@Composable
private fun Servers(
    title: String,
    servers: List<String>,
    empty: String,
    removable: (String) -> Boolean,
    onRemove: (String) -> Unit,
) = Group(title) {
    if (servers.isEmpty()) {
        Note(empty)
    }
    servers.forEach { server ->
        ListRow(server) {
            if (removable(server)) {
                IconButton(Icons.Close, "Remove $server", { onRemove(server) })
            }
        }
    }
}

@Composable
fun RoomsPage(state: AppState, model: ManageModel, back: () -> Unit) {
    val view = state.rooms.view
    val channels = remember(view, model.id) { state.rooms.channelsOf(model.id) }
    SettingsPage(
        "Rooms",
        "The rooms and categories people see in the sidebar, in this order.",
        back,
    ) {
        if (model.rights.allows(RoomRights::manageRooms)) {
            val create = { kind: ChannelKind ->
                state.overlay = Overlay.Create(CreateTarget(model.id, null, kind))
            }
            Row(
                Modifier.padding(Sizes.FieldPadding),
                horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
            ) {
                Button("Create room", { create(ChannelKind.ROOM) })
                Button("Create category", { create(ChannelKind.CATEGORY) })
            }
        }
        if (channels.isEmpty()) {
            Note("No rooms here yet.")
        }
        channels.forEach { ChannelRow(state, model, it) }
    }
}

@Composable
private fun ChannelRow(state: AppState, model: ManageModel, channel: Channel) {
    val category = channel.kind == ChannelKind.CATEGORY
    val move = { place: Place ->
        state.client.server(ServerCommand.MoveChannel(model.id, channel.id, place))
    }
    ListRow(
        channel.name,
        Modifier.padding(
            start = Indent * channel.depth.toInt().coerceAtMost(DEEPEST_INDENT),
        ),
        color = if (category) Palette.TextSecondary else Palette.Text,
        onClick = { state.page = Page.RoomSettings(channel.id, Page.RoomSettings(model.id)) }
            .takeIf { state.rooms.room(channel.id) != null },
        leading = {
            Glyph(
                when {
                    category -> Icons.ChevronDown
                    channel.isVoice -> Icons.Volume
                    else -> Icons.Channel
                },
                color = Palette.Muted,
            )
        },
    ) {
        if (state.rooms.mayArrange(model.id, channel.id)) {
            IconButton(Icons.ChevronUp, "Move ${channel.name} up", { move(Place.Up) })
            IconButton(Icons.ChevronDown, "Move ${channel.name} down", { move(Place.Down) })
            IconButton(Icons.Delete, "Remove ${channel.name} from the space", {
                state.overlay = Overlay.Delete(model.id, channel.id, channel.name, category)
            })
        }
    }
}
