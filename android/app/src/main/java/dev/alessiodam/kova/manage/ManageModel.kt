package dev.alessiodam.kova.manage

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.Addresses
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.EventLevels
import dev.alessiodam.kova.core.Membership
import dev.alessiodam.kova.core.Permission
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.RoomEvent
import dev.alessiodam.kova.core.RoomOutcome
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.RoomSettings
import dev.alessiodam.kova.core.ServerAccess
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.core.ServerEvent
import dev.alessiodam.kova.core.ServerMember
import dev.alessiodam.kova.core.SpacePermission
import dev.alessiodam.kova.core.SpaceReport
import dev.alessiodam.kova.members.MembersModel

class PolicyServer(val server: String?)

@Stable
class ManageModel(
    private val client: ClientInterface,
    val id: String,
    val space: Boolean,
    private val spaceId: String?,
    given: RoomRights?,
    private val later: (() -> Unit) -> Unit,
) {
    val members = MembersModel(client, id)
    var rights by mutableStateOf(given)
        private set
    var part by mutableStateOf<Part?>(null)
    var settings by mutableStateOf<RoomSettings?>(null)
        private set
    var permissions by mutableStateOf(emptyList<SpacePermission>())
        private set
    var report by mutableStateOf<SpaceReport?>(null)
    var levels by mutableStateOf<EventLevels?>(null)
        private set
    var addresses by mutableStateOf<Addresses?>(null)
        private set
    var access by mutableStateOf<ServerAccess?>(null)
        private set
    var policy by mutableStateOf<PolicyServer?>(null)
        private set
    var ranked by mutableStateOf(emptyList<ServerMember>())
        private set
    var plain by mutableStateOf(0)
        private set
    var outcomes by mutableStateOf(emptyList<RoomOutcome>())
        private set
    val people = mutableStateMapOf<Membership, List<ServerMember>>()
    val known = mutableStateMapOf<String, Membership>()
    val roles get() = members.roles
    private var sent: ServerCommand? = null

    fun load() {
        if (space) {
            client.loadChannels(id)
        }
        client.server(ServerCommand.LoadSettings(id))
        reloadRoles()
        client.server(ServerCommand.LoadMemberList(id))
        client.room(RoomCommand.LoadAddresses(id))
        client.room(RoomCommand.LoadServerAccess(id))
        client.room(RoomCommand.LoadPolicyServer(id))
        loadPeople()
    }

    fun loadPeople() =
        listOf(Membership.INVITED, Membership.KNOCKING, Membership.BANNED).forEach {
            client.server(ServerCommand.LoadPeople(id, it))
        }

    fun loadLevels() = client.server(ServerCommand.LoadEventLevels(id))

    fun changed() {
        client.server(ServerCommand.LoadSettings(id))
        client.server(ServerCommand.LoadMemberList(id))
        reloadRoles()
        loadPeople()
        members.reload()
        if (levels != null) {
            loadLevels()
        }
    }

    fun send(command: ServerCommand) {
        sent = command
        client.server(command)
    }

    fun setLevel(userId: String, level: Long) = send(ServerCommand.SetLevel(id, userId, level))

    fun roomChanged(next: RoomRights?) {
        if (next != rights) {
            rights = next
            reloadRoles()
        }
        client.server(ServerCommand.LoadSettings(id))
    }

    private fun applied(command: ServerCommand?): Boolean {
        when (command) {
            is ServerCommand.SaveSettings -> settings = settings?.with(command.update)
            is ServerCommand.SetPermission ->
                roles?.let { members.rolesChanged(it.with(command.permission, command.level)) }
            is ServerCommand.SaveCustomRoles ->
                roles?.let { members.rolesChanged(it.copy(custom = command.roles)) }
            is ServerCommand.SetEventLevel ->
                levels = levels?.with(command.slot, command.level)
            is ServerCommand.RepairLevels -> settings = settings?.copy(weakLevels = emptyList())
            is ServerCommand.AllowCalls -> settings = settings?.copy(closedCalls = emptyList())
            is ServerCommand.SetLevel -> levelSet(command.userId, command.level)
            is ServerCommand.Moderate -> people.keys.toList().forEach { membership ->
                people[membership] =
                    people.getValue(membership).filter { it.userId != command.userId }
            }
            else -> return false
        }
        return true
    }

    private fun levelSet(userId: String, level: Long) {
        val person = ranked.firstOrNull { it.userId == userId }
            ?: members.find(userId)?.let {
                ServerMember(
                    it.userId,
                    it.name,
                    it.avatar,
                    it.powerLevel,
                    Membership.JOINED,
                    null,
                    null,
                )
            }
            ?: return
        val before = ranked.size
        ranked = ranked.with(person, level)
        plain += before - ranked.size
        members.reload()
    }

    fun spreads(): List<Pair<Permission, Spread>> = if (space) {
        permissions.mapNotNull { found -> spreadOf(found)?.let { found.permission to it } }
    } else {
        roles?.permissions.orEmpty().map { it.permission to Spread(it.level, false) }
    }

    fun roomsWith(permission: Permission) =
        permissions.firstOrNull { it.permission == permission }?.levels.orEmpty()
            .sumOf { it.count.toInt() }

    fun handle(event: ServerEvent) {
        members.handle(event)
        when (event) {
            is ServerEvent.Settings -> if (event.roomId == id) settings = event.settings
            is ServerEvent.SpaceRoles -> if (event.spaceId == id) permissions = event.permissions
            is ServerEvent.SpaceApplied -> if (event.spaceId == id) {
                report = event.report
                changed()
            }
            is ServerEvent.EventLevels -> if (event.roomId == id) levels = event.levels
            is ServerEvent.People -> if (event.roomId == id) {
                people[event.membership] = event.people
            }
            is ServerEvent.Members -> if (event.roomId == id) membersLoaded(event)
            is ServerEvent.Checked -> if (event.roomId == id) {
                event.members.forEach { known[it.userId] = it.membership }
            }
            is ServerEvent.Invited -> if (event.roomId == id) {
                outcomes = event.results
                event.results.filter { it.problem == null }
                    .forEach { known[it.roomId] = Membership.INVITED }
                loadPeople()
            }
            is ServerEvent.Done -> {
                if (!applied(sent)) {
                    changed()
                    later(::changed)
                }
                sent = null
            }
            is ServerEvent.Failed -> sent = null
            else -> Unit
        }
    }

    fun handle(event: RoomEvent) {
        when (event) {
            is RoomEvent.Addresses -> if (event.roomId == id) addresses = event.addresses
            is RoomEvent.PolicyServer -> if (event.roomId == id) policy = PolicyServer(event.server)
            is RoomEvent.ServerAccess -> if (event.roomId == id) access = event.access
            else -> Unit
        }
    }

    private fun reloadRoles() {
        client.server(ServerCommand.LoadRoles(id, spaceId))
        if (space) {
            client.server(ServerCommand.LoadSpaceRoles(id))
        }
    }

    private fun membersLoaded(event: ServerEvent.Members) {
        val found = event.members.filter { it.powerLevel != MEMBER_LEVEL }
        ranked = if (event.first) found else ranked + found
        plain = event.joined.toInt() - ranked.size
    }
}
