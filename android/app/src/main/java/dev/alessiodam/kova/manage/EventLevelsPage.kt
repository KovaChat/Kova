package dev.alessiodam.kova.manage

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.EventLevel
import dev.alessiodam.kova.core.LevelSlot
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.settings.Group
import dev.alessiodam.kova.settings.SaveField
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

@Composable
fun EventLevelsPage(state: AppState, model: ManageModel, back: () -> Unit) {
    SettingsPage(
        "Advanced permissions",
        "The level a person needs to send each kind of event. The switches of the roles cover the usual ones, so change these only when you know what they do.",
        back,
    ) {
        val levels = model.levels
        if (levels == null) {
            Note("Loading the levels.")
            return@SettingsPage
        }
        val own = model.roles?.ownLevel
        val editable = { level: Long ->
            model.rights.allows(RoomRights::setPowerLevels) && (own == null || level <= own)
        }
        val set = { slot: LevelSlot ->
            { level: Long -> model.send(ServerCommand.SetEventLevel(model.id, slot, level)) }
        }
        Note("Members have level 0, moderators 50, admins 100.")
        Group("Everything else") {
            LevelRow("Messages of any other type", levels.messages, editable(levels.messages), onSet = set(LevelSlot.Messages))
            LevelRow("Settings of any other type", levels.state, editable(levels.state), onSet = set(LevelSlot.State))
            LevelRow("New members start with", levels.members, editable(levels.members), onSet = set(LevelSlot.Members))
        }
        Group("Single event types") {
            levels.events.forEach { entry: EventLevel ->
                val slot = LevelSlot.Event(entry.event)
                val title = eventTitle(entry.event)
                LevelRow(
                    title ?: entry.event,
                    entry.level,
                    editable(entry.level),
                    detail = entry.event.takeIf { title != null },
                    onReset = {
                        model.send(ServerCommand.SetEventLevel(model.id, slot, null))
                    },
                    onSet = set(slot),
                )
            }
            if (model.rights.allows(RoomRights::setPowerLevels)) {
                AddEventType { event, level -> set(LevelSlot.Event(event))(level) }
            }
        }
    }
}

private fun levelProblem(typed: String) =
    if (typed.toLongOrNull() == null) "The level must be a whole number." else null

@Composable
private fun AddEventType(onAdd: (String, Long) -> Unit) {
    val event = rememberTextFieldState()
    Note("Add an event type. People below the level can't send it.")
    Field(
        event,
        "Event type, like m.room.topic",
        Modifier.padding(horizontal = Sizes.FieldPadding),
        keyboard = Keyboards.Url,
    )
    Spacer(Modifier.height(Sizes.Gap))
    SaveField("Level", {
        onAdd(event.trimmed(), it.toLong())
        event.clearText()
    }, accept = "Add", keyboard = Keyboards.Number) {
        if (event.trimmed().isEmpty()) "Fill in an event type and a whole number." else levelProblem(it)
    }
}

@Composable
private fun LevelRow(
    title: String,
    level: Long,
    editable: Boolean,
    detail: String? = null,
    onReset: (() -> Unit)? = null,
    onSet: (Long) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    ListRow(title, detail = detail) {
        if (onReset != null && editable) {
            Button("Use the default", onReset, kind = ButtonKind.Quiet)
        }
        if (editable) {
            Button("$level", { open = !open })
        } else {
            Line("$level", style = LocalType.current.label, color = Palette.Muted)
        }
    }
    if (open && editable) {
        SaveField("Level", {
            open = false
            onSet(it.toLong())
        }, given = "$level", keyboard = Keyboards.Url, problemOf = ::levelProblem)
    }
}
