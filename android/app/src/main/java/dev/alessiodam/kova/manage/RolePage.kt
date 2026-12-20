package dev.alessiodam.kova.manage

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.core.CustomRole
import dev.alessiodam.kova.core.Permission
import dev.alessiodam.kova.core.Roles
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.core.SpaceChange
import dev.alessiodam.kova.core.canSetLevel
import dev.alessiodam.kova.core.canSetPermission
import dev.alessiodam.kova.settings.ActionRow
import dev.alessiodam.kova.settings.Group
import dev.alessiodam.kova.settings.SaveField
import dev.alessiodam.kova.settings.SettingsPage
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SwitchRow

private const val SHOWN_PEOPLE = 12
@Composable
fun RolePage(state: AppState, model: ManageModel, level: Long, back: () -> Unit) {
    val roles = model.roles ?: return
    val title = roles.options().firstOrNull { it.first == level }?.second ?: "Level $level"
    val custom = roles.custom.firstOrNull { it.level == level }
    val save = { next: List<CustomRole> ->
        model.send(ServerCommand.SaveCustomRoles(model.id, next))
    }
    SettingsPage(title, "Power level $level", back) {
        if (custom != null && model.rights.allows(RoomRights::setCustomRoles) && level < roles.ownLevel) {
            Group("Name") {
                SaveField("Role name", { name ->
                    save(roles.custom.map { if (it.level == level) it.copy(name = name) else it })
                }, given = custom.name, accept = "Save name")
            }
            ActionRow("Delete role", "People keep their power level.", "Delete", {
                save(roles.custom.filter { it.level != level })
                back()
            }, danger = true)
        }
        if (level != MEMBER_LEVEL) {
            PeopleWith(state, model, roles, level)
        }
        model.report?.let { Report(it) { model.report = null } }
        Group("Permissions") {
            model.spreads().forEach { (permission, spread) ->
                PermissionRow(state, model, roles, level, permission, spread)
            }
        }
    }
}

@Composable
private fun PeopleWith(state: AppState, model: ManageModel, roles: Roles, level: Long) {
    val people = model.ranked.filter {
        it.powerLevel == level || level == ADMIN_LEVEL && it.powerLevel > level
    }
    Group("People with this role") {
        if (people.isEmpty()) {
            Note("Nobody yet. Give it to someone under Members.")
        }
        people.take(SHOWN_PEOPLE).forEach { person ->
            val own = person.userId == state.rooms.view.own?.userId
            val removable = canSetLevel(roles, person.powerLevel, own, MEMBER_LEVEL) &&
                (!own || people.size > 1)
            ListRow(
                state.people.name(person.userId, person.name),
                detail = person.userId,
                leading = { Avatar(person.userId, person.avatar, Sizes.AvatarList) },
            ) {
                if (removable) {
                    Button("Remove", {
                        setLevel(state, model, person.userId, MEMBER_LEVEL, own)
                    }, kind = ButtonKind.Quiet)
                }
            }
        }
        if (people.size > SHOWN_PEOPLE) {
            Note("${people.size - SHOWN_PEOPLE} more")
        }
    }
}

fun setLevel(state: AppState, model: ManageModel, userId: String, level: Long, own: Boolean) {
    val apply = {
        if (model.space) {
            askSpace(state, model, SpaceChange.Person(userId, level), model.joinedRooms(state) + 1)
        } else {
            model.setLevel(userId, level)
        }
    }
    if (own) {
        state.overlay = Overlay.Confirm(
            "Lower your own role?",
            "Lower",
            "Only someone with a higher role can give it back to you.",
            danger = true,
            onAccept = apply,
        )
    } else {
        apply()
    }
}

private fun ManageModel.joinedRooms(state: AppState) =
    state.rooms.channelsOf(id).count { state.rooms.room(it.id) != null }

private fun askSpace(state: AppState, model: ManageModel, change: SpaceChange, rooms: Int) {
    model.report = null
    state.launch {
        state.overlay = Overlay.Confirm(
            "Change this in ${if (rooms == 1) "1 room" else "$rooms rooms"}?",
            "Change",
            "It applies to the space and the rooms in it. Rooms where you can't change roles are left out.",
        ) { state.client.server(ServerCommand.ApplyToSpace(model.id, change)) }
    }
}

@Composable
private fun PermissionRow(
    state: AppState,
    model: ManageModel,
    roles: Roles,
    level: Long,
    permission: Permission,
    spread: Spread,
) {
    val on = level >= spread.highest
    val next = if (on) roles.levelAbove(level) else level
    val allowed = next != null && canSetPermission(roles, spread.highest, next)
    val (title, detail) = permissionText(permission, model.space)
    val shown = if (spread.mixed) "$detail Differs between rooms." else detail
    if (!allowed) {
        ListRow(title, detail = shown, titleLines = 2) {
            Line(if (on) "Allowed" else "Not allowed", style = LocalType.current.label, color = Palette.Muted)
        }
        return
    }
    SwitchRow(
        title,
        on,
        {
            if (model.space) {
                val change = SpaceChange.Permission(permission, next)
                askSpace(state, model, change, model.roomsWith(permission))
            } else {
                model.send(ServerCommand.SetPermission(model.id, permission, next))
            }
        },
        detail = shown,
    )
}
