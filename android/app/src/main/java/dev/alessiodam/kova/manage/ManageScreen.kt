package dev.alessiodam.kova.manage

import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.Membership
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.packs.PacksPage
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Panes
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.Separator

enum class Part(val label: String, val icon: Icon, val access: Boolean = false) {
    Overview("Overview", Icons.Edit),
    Roles("Roles", Icons.ShieldAccount),
    Members("Members", Icons.Members),
    Rooms("Rooms", Icons.Channel),
    Emoji("Emoji", Icons.Emoji),
    Invites("Invites", Icons.AccountPlus, access = true),
    Bans("Banned people", Icons.Ban, access = true),
    Addresses("Addresses", Icons.Link, access = true),
    Homeservers("Homeservers", Icons.Compass, access = true),
    Policy("Policy server", Icons.ShieldCheck, access = true),
}

@Composable
fun ManageScreen(state: AppState, model: ManageModel, onBack: () -> Unit) {
    val part = model.part
    var last by remember(model) { mutableStateOf(part ?: Part.Overview) }
    part?.let { last = it }
    val back = { model.part = null }
    LaunchedEffect(model) {
        model.load()
        state.packs.load(model.id)
    }
    Panes(
        part != null,
        back,
        below = { PartList(state, model, onBack) { model.part = it } },
        empty = { PartPage(state, model, last, onBack) },
    ) { PartPage(state, model, last, back) }
}

@Composable
private fun PartPage(state: AppState, model: ManageModel, part: Part, back: () -> Unit) =
    when (part) {
        Part.Overview -> OverviewPage(state, model, back)
        Part.Roles -> RolesPage(state, model, back)
        Part.Members -> MembersPage(state, model, back)
        Part.Rooms -> RoomsPage(state, model, back)
        Part.Emoji -> PacksPage(state, model.id, back)
        Part.Invites -> WaitingPage(state, model, back)
        Part.Bans -> BansPage(state, model, back)
        Part.Addresses -> AddressesPage(state, model, back)
        Part.Homeservers -> HomeserversPage(state, model, back)
        Part.Policy -> PolicyServerPage(state, model, back)
    }

private fun shows(part: Part, model: ManageModel, state: AppState): Boolean {
    val rights = model.rights
    val people = model.people
    return when (part) {
        Part.Overview, Part.Roles, Part.Members -> true
        Part.Rooms -> model.space
        Part.Emoji -> rights.allows(RoomRights::editEmoji) || state.packs.library?.packs.orEmpty().isNotEmpty()
        Part.Invites -> rights.allows(RoomRights::invite) ||
            listOf(Membership.KNOCKING, Membership.INVITED).any { people[it].orEmpty().isNotEmpty() }
        Part.Bans -> rights.allows(RoomRights::ban) || people[Membership.BANNED].orEmpty().isNotEmpty()
        Part.Addresses -> rights.allows(RoomRights::setAddresses) ||
            model.addresses?.let { it.main != null || it.other.isNotEmpty() || it.listed } == true
        Part.Homeservers -> rights.allows(RoomRights::setServerAccess) ||
            model.access?.let { it.denied.isNotEmpty() || !it.forEveryone() } == true
        Part.Policy -> model.policy?.server != null ||
            !model.space && state.features.policyServers && rights.allows(RoomRights::setPolicyServer)
    }
}

@Composable
private fun PartList(
    state: AppState,
    model: ManageModel,
    onBack: () -> Unit,
    onOpen: (Part) -> Unit,
) {
    val name = model.settings?.name.orEmpty().ifEmpty { state.placeName(model.id) }
    val (access, main) = Part.entries
        .filter { shows(it, model, state) }
        .partition { it.access }
    ListPane(
        name,
        onBack,
        detail = if (model.space) "Space settings" else "Room settings",
    ) {
        item { SectionLabel(if (model.space) "Space" else "Room") }
        items(main, { it }) { PartRow(it, model, onOpen) }
        if (access.isNotEmpty()) {
            item { SectionLabel("Access") }
        }
        items(access, { it }) { PartRow(it, model, onOpen) }
        item {
            Separator()
            MenuRow(
                Icons.LogOut,
                if (model.space) "Leave space" else "Leave room",
                {
                    state.overlay = if (model.space) {
                        Overlay.LeaveSpace(model.id, name)
                    } else {
                        Overlay.Leave(model.id, name, false)
                    }
                },
                danger = true,
            )
        }
    }
}

@Composable
private fun PartRow(part: Part, model: ManageModel, onOpen: (Part) -> Unit) {
    val waiting = model.people[Membership.KNOCKING].orEmpty().size
    MenuRow(
        part.icon,
        part.label,
        { onOpen(part) },
        detail = if (part == Part.Invites && waiting > 0) "$waiting asked to join" else null,
        opens = true,
    )
}
