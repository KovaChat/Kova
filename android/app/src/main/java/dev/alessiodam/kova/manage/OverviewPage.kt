package dev.alessiodam.kova.manage

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.compose.rememberPicturePicker
import dev.alessiodam.kova.core.Access
import dev.alessiodam.kova.core.AvatarChange
import dev.alessiodam.kova.core.History
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.RoomSettings
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.core.SettingsUpdate
import dev.alessiodam.kova.settings.ActionRow
import dev.alessiodam.kova.settings.Fact
import dev.alessiodam.kova.settings.Group
import dev.alessiodam.kova.settings.SettingsPage
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.SwitchRow
import dev.alessiodam.kova.ui.avatarShape

private const val GUESTS = "Guests can join without an account"
private const val ENCRYPTION = "End-to-end encryption"
private val Histories = listOf(
    History.ANYONE to "Anyone",
    History.MEMBERS to "Members",
    History.SINCE_INVITED to "Since invited",
    History.SINCE_JOINED to "Since joined",
)

@Composable
fun OverviewPage(state: AppState, model: ManageModel, back: () -> Unit) {
    val what = if (model.space) "space" else "room"
    SettingsPage(
        "Overview",
        "The name, topic and image of this $what, and who can join it.",
        back,
    ) {
        val settings = model.settings
        if (settings == null) {
            Note("Loading the settings.")
        } else {
            Repairs(state, model, settings)
            key(settings.withoutRights()) { Overview(state, model, settings) }
        }
    }
}

private fun RoomSettings.withoutRights() =
    copy(canEdit = false, canManageChannels = false, canInvite = false, canUpgrade = false)

@Composable
private fun Overview(state: AppState, model: ManageModel, settings: RoomSettings) {
    val name = rememberTextFieldState(settings.name)
    val topic = rememberTextFieldState(settings.topic)
    val before = remember { draftOf(settings) }
    var draft by remember { mutableStateOf(before) }
    val rights = model.rights
    val names = rights.allows(RoomRights::setName)
    val topics = rights.allows(RoomRights::setTopic)
    val wanted = draft.within(rights, before)
    val wantedName = if (names) name.text.toString() else settings.name
    val wantedTopic = if (topics) topic.text.toString() else settings.topic
    val changed = wanted != before || wantedName != settings.name || wantedTopic != settings.topic
    val save = {
        model.send(
            ServerCommand.SaveSettings(
                model.id,
                SettingsUpdate(
                    wantedName.trim(),
                    wantedTopic.trim(),
                    wanted.picture,
                    wanted.access,
                    wanted.allowed,
                    wanted.encrypted,
                    wanted.history,
                    wanted.guests.takeIf { it != settings.guests },
                ),
            ),
        )
    }
    val reset = {
        draft = before
        name.setTextAndPlaceCursorAtEnd(settings.name)
        topic.setTextAndPlaceCursorAtEnd(settings.topic)
    }
    if (changed) {
        SaveRow(save, reset)
    }
    Group("Image") {
        Picture(state, model, settings, wanted.picture, rights.allows(RoomRights::setAvatar)) {
            draft = draft.copy(picture = it)
        }
    }
    Group(if (settings.isSpace) "Space name" else "Room name") {
        if (names) Field(name, "Name") else Fact(settings.name.ifEmpty { "No name" })
    }
    Group("Topic") {
        if (topics) {
            Field(topic, "What is it about?", lines = TextFieldLineLimits.MultiLine(1, 6))
        } else {
            Fact(settings.topic.ifEmpty { "No topic" })
        }
    }
    Joining(state, model, draft, before) { draft = it }
    Reading(rights, draft, before) { draft = it }
    Group("More") {
        if (rights.allows(RoomRights::setGuests)) {
            SwitchRow(GUESTS, draft.guests, { draft = draft.copy(guests = it) })
        } else {
            Fact("Guests without an account", if (settings.guests) "Can join" else "Can't join")
        }
        if (!settings.isSpace) {
            if (settings.encrypted || !rights.allows(RoomRights::setEncryption)) {
                Fact(ENCRYPTION, if (settings.encrypted) "On" else "Off")
            } else {
                SwitchRow(
                    ENCRYPTION,
                    draft.encrypted,
                    { draft = draft.copy(encrypted = it) },
                    detail = "It can't be turned off once it is on.",
                )
            }
        }
        Version(state, model, settings)
        Deletion(state, model, settings)
    }
    if (changed) {
        SaveRow(save, reset)
    }
}

@Composable
private fun Deletion(state: AppState, model: ManageModel, settings: RoomSettings) {
    val space = state.rooms.view.space ?: return
    if (state.rooms.channelsOf(space).none { it.id == model.id } || !state.rooms.mayArrange(space, model.id)) {
        return
    }
    ActionRow(
        if (settings.isSpace) "Delete category" else "Delete room",
        null,
        "Delete",
        { state.overlay = Overlay.Delete(space, model.id, settings.name, settings.isSpace) },
        danger = true,
    )
}

@Composable
private fun Joining(
    state: AppState,
    model: ManageModel,
    draft: Draft,
    before: Draft,
    onChange: (Draft) -> Unit,
) = Group("Who can join") {
    val chosen = { from: Draft, access: Access ->
        from.access == access || access == Access.SERVER_MEMBERS && from.bySpace
    }
    if (!model.rights.allows(RoomRights::setAccess)) {
        val title = Accesses.firstOrNull { (access) -> chosen(before, access) }?.second.orEmpty()
        val spaces = state.rooms.spaces.filter { before.bySpace && it.id in before.allowed }
        val named = if (spaces.isEmpty()) title else "$title: ${spaces.joinToString { it.name }}"
        val asks = before.access == Access.KNOCK_OR_SERVER_MEMBERS
        Fact(if (asks) "$named. Other people can ask to join." else named)
        return@Group
    }
    Accesses.forEach { (access, title, detail) ->
        RadioRow(title, chosen(draft, access), { onChange(draft.copy(access = access)) }, detail)
    }
    if (draft.bySpace) {
        AllowedSpaces(state, model, draft, onChange)
    }
}

@Composable
private fun Reading(rights: RoomRights?, draft: Draft, before: Draft, onChange: (Draft) -> Unit) =
    Group("Who can read old messages") {
        if (rights.allows(RoomRights::setHistory)) {
            Histories.forEach { (history, title) ->
                RadioRow(title, draft.history == history, { onChange(draft.copy(history = history)) })
            }
        } else {
            Histories.filter { it.first == before.history }.forEach { Fact(it.second) }
        }
    }

@Composable
private fun SaveRow(onSave: () -> Unit, onReset: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap, Alignment.End),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Note("You have unsaved changes", Modifier.weight(1f))
        Button("Reset", onReset, kind = ButtonKind.Quiet)
        Button("Save changes", onSave, kind = ButtonKind.Primary)
    }
}

@Composable
private fun Picture(
    state: AppState,
    model: ManageModel,
    settings: RoomSettings,
    change: AvatarChange,
    editable: Boolean,
    onChange: (AvatarChange) -> Unit,
) {
    val pick = rememberPicturePicker(state) { onChange(AvatarChange.Set(it)) }
    Row(
        Modifier.padding(horizontal = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Avatar(
            model.id,
            settings.avatar.takeIf { change == AvatarChange.Keep },
            Sizes.AvatarCard,
            shape = if (model.space) Shapes.Avatar else avatarShape(),
        )
        if (editable) {
            Button("Upload image", pick)
            if (settings.avatar != null && change == AvatarChange.Keep) {
                Button("Remove image", { onChange(AvatarChange.Remove) }, kind = ButtonKind.Quiet)
            }
        }
    }
    if (change is AvatarChange.Set) {
        Note("The new image shows after you save.")
    }
}
