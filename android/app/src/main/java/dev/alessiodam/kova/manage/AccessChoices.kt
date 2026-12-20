package dev.alessiodam.kova.manage

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.core.Access
import dev.alessiodam.kova.core.AvatarChange
import dev.alessiodam.kova.core.History
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.RoomSettings
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.ui.CheckRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SwitchRow

val Accesses = listOf(
    Triple(
        Access.INVITE_ONLY,
        "Invite only",
        "People need an invite from an admin or moderator.",
    ),
    Triple(
        Access.PUBLIC,
        "Anyone with the link",
        "Anyone on any homeserver can join, no invite needed.",
    ),
    Triple(
        Access.KNOCK,
        "Ask to join",
        "Anyone can ask, and an admin or moderator lets them in.",
    ),
    Triple(
        Access.SERVER_MEMBERS,
        "Members of another space",
        "People in a space you pick can join without an invite.",
    ),
)
data class Draft(
    val access: Access,
    val allowed: List<String>,
    val encrypted: Boolean,
    val history: History,
    val guests: Boolean,
    val picture: AvatarChange = AvatarChange.Keep,
) {
    val bySpace get() = access == Access.SERVER_MEMBERS || access == Access.KNOCK_OR_SERVER_MEMBERS
}

fun Draft.within(rights: RoomRights?, before: Draft): Draft {
    val access = rights.allows(RoomRights::setAccess)
    return Draft(
        if (access) this.access else before.access,
        if (access) allowed else before.allowed,
        if (rights.allows(RoomRights::setEncryption)) encrypted else before.encrypted,
        if (rights.allows(RoomRights::setHistory)) history else before.history,
        if (rights.allows(RoomRights::setGuests)) guests else before.guests,
        if (rights.allows(RoomRights::setAvatar)) picture else before.picture,
    )
}

fun draftOf(settings: RoomSettings) = Draft(
    settings.access,
    settings.allowedSpaces,
    settings.encrypted,
    settings.history,
    settings.guests,
)

@Composable
fun AllowedSpaces(
    state: AppState,
    model: ManageModel,
    draft: Draft,
    onChange: (Draft) -> Unit,
) {
    val spaces = state.rooms.spaces.filter { it.id != model.id }
    if (spaces.isEmpty()) {
        Note("You are in no other space yet.")
        return
    }
    Note("Spaces whose members can join")
    spaces.forEach { space ->
        CheckRow(
            space.name,
            space.id in draft.allowed,
            { picked ->
                val allowed = if (picked) draft.allowed + space.id else draft.allowed - space.id
                onChange(draft.copy(allowed = allowed))
            },
        )
    }
    SwitchRow(
        "Other people can ask to join",
        draft.access == Access.KNOCK_OR_SERVER_MEMBERS,
        { asks ->
            val access = if (asks) Access.KNOCK_OR_SERVER_MEMBERS else Access.SERVER_MEMBERS
            onChange(draft.copy(access = access))
        },
    )
}
