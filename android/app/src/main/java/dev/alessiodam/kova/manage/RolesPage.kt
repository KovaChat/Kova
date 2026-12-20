package dev.alessiodam.kova.manage

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.CustomRole
import dev.alessiodam.kova.core.LeftOutReason
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.core.SpaceReport
import dev.alessiodam.kova.settings.ActionRow
import dev.alessiodam.kova.settings.Group
import dev.alessiodam.kova.settings.SettingsPage
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SlidingPane

private const val LEVEL_HINT =
    "A role can do everything that needs its power level or less. Moderators have 50, admins 100."

private sealed interface Shown {
    data class Role(val level: Long) : Shown
    data object New : Shown
    data object Events : Shown
}

@Composable
fun RolesPage(state: AppState, model: ManageModel, back: () -> Unit) {
    var shown by remember(model) { mutableStateOf<Shown?>(null) }
    var last by remember(model) { mutableStateOf<Shown>(Shown.New) }
    shown?.let { last = it }
    val close = { shown = null }
    SlidingPane(shown != null, close, below = { RoleList(state, model, back) { shown = it } }) {
        when (val page = last) {
            is Shown.Role -> key(page) { RolePage(state, model, page.level, close) }
            Shown.New -> NewRole(state, model, close)
            Shown.Events -> EventLevelsPage(state, model, close)
        }
    }
}

@Composable
private fun RoleList(
    state: AppState,
    model: ManageModel,
    back: () -> Unit,
    onOpen: (Shown) -> Unit,
) {
    val what = if (model.space) "space" else "room"
    SettingsPage(
        "Roles",
        "Roles set what people can do in this $what. They map to Matrix power levels.",
        back,
    ) {
        val roles = model.roles
        if (roles == null) {
            Note("Loading the roles.")
            return@SettingsPage
        }
        model.settings?.let { Repairs(state, model, it) }
        model.report?.let { Report(it) { model.report = null } }
        roles.options().forEach { (level, name) ->
            val count = if (level == MEMBER_LEVEL) {
                model.plain
            } else {
                model.ranked.count { it.powerLevel == level || level == ADMIN_LEVEL && it.powerLevel > level }
            }
            ListRow(name, detail = "Power level $level", onClick = { onOpen(Shown.Role(level)) }) {
                Line("$count", style = LocalType.current.label, color = Palette.Muted)
            }
        }
        if (model.rights.allows(RoomRights::setCustomRoles)) {
            Button("Create role", { onOpen(Shown.New) }, Modifier.padding(vertical = Sizes.Gap))
        }
        Group("Advanced") {
            ListRow(
                "Advanced permissions",
                detail = "The level each kind of event needs.",
                onClick = {
                    model.loadLevels()
                    onOpen(Shown.Events)
                },
            )
        }
    }
}

@Composable
fun Report(report: SpaceReport, onClose: () -> Unit) {
    val changed = report.changed.toInt()
    val left = report.leftOut.size
    val where = if (changed == 1) "1 room" else "$changed rooms"
    val summary = when {
        changed == 0 && left == 0 -> "Nothing had to change."
        left == 0 -> "Changed in $where."
        else -> "Changed in $where, $left left out."
    }
    val details = report.leftOut.joinToString("\n") { entry ->
        val reason = when (val why = entry.reason) {
            LeftOutReason.NoPermission -> "you can't change roles there"
            LeftOutReason.LevelAboveYours -> "it needs a higher role than yours"
            LeftOutReason.TargetOutranksYou -> "they have the same role as you or higher"
            LeftOutReason.YourOwnLevel -> "your own role is never changed this way"
            is LeftOutReason.AlsoInSpace -> "it is also part of ${why.value}"
            is LeftOutReason.Failed -> why.value.message
        }
        "${entry.name}: $reason"
    }
    ActionRow(summary, details.ifEmpty { null }, "Close", onClose)
}

@Composable
private fun NewRole(state: AppState, model: ManageModel, back: () -> Unit) {
    val name = rememberTextFieldState()
    val level = rememberTextFieldState()
    val custom = model.roles?.custom.orEmpty()
    val problem = roleProblem(name.trimmed(), level.trimmed(), custom)
    val typed = name.trimmed().isNotEmpty() && level.trimmed().isNotEmpty()
    SettingsPage("Create role", LEVEL_HINT, back) {
        Group("Role name") { Field(name, "Role name") }
        Group("Power level") { Field(level, "1 to 99", keyboard = Keyboards.Number) }
        if (typed && problem != null) {
            Note(problem, color = Palette.Error)
        }
        Button(
            "Create role",
            {
                val role = CustomRole(name.trimmed(), level.trimmed().toLong())
                model.send(ServerCommand.SaveCustomRoles(model.id, custom + role))
                back()
            },
            Modifier.padding(top = Sizes.Padding),
            kind = ButtonKind.Primary,
            enabled = problem == null,
        )
    }
}
