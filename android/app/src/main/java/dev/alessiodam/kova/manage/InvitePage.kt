package dev.alessiodam.kova.manage

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.localPart
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.ExploreCommand
import dev.alessiodam.kova.core.IdentityCommand
import dev.alessiodam.kova.core.Membership
import dev.alessiodam.kova.core.Person
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.core.phoneNumber
import dev.alessiodam.kova.members.nextRequestId
import dev.alessiodam.kova.settings.ActionRow
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.CheckMark
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import kotlinx.coroutines.delay

private const val SEARCH_DELAY_MS = 300L
private const val SHORTEST_SEARCH = 2
private const val CHECKED_AT_ONCE = 100

fun emailIn(query: String): String? {
    val (name, domain) = query.split('@', limit = 2).takeIf { it.size == 2 } ?: return null
    val valid = name.isNotEmpty() && '.' in domain.trim('.') &&
        domain == domain.trim('.') && query.none { it in " :," }
    return query.takeIf { valid }
}

private fun isContact(query: String) = emailIn(query) != null || phoneNumber(query) != null

private fun wholeId(query: String) =
    query.startsWith('@') && ':' in query && query.none { it == ' ' } &&
        query.substringAfter(':').isNotEmpty()

@Composable
fun InvitePage(state: AppState, model: ManageModel, back: () -> Unit) {
    val input = rememberTextFieldState()
    val typed = input.trimmed()
    var request by remember { mutableStateOf(0uL) }
    var picked by remember { mutableStateOf(emptyList<String>()) }
    LaunchedEffect(Unit) {
        state.client.loadPeople()
        state.client.server(ServerCommand.LoadSettings(model.id))
        state.client.identity(IdentityCommand.Load)
    }
    LaunchedEffect(typed) {
        delay(SEARCH_DELAY_MS)
        if (typed.length >= SHORTEST_SEARCH && !isContact(typed)) {
            request = nextRequestId()
            state.client.explore(ExploreCommand.People(request, typed.trimStart('@')))
        }
    }
    val people = candidates(state, typed, state.directory.found(request))
    LaunchedEffect(people) {
        val unknown = people.map { it.userId }
            .filter { it !in model.known }
            .take(CHECKED_AT_ONCE)
        if (unknown.isNotEmpty()) {
            state.client.server(ServerCommand.CheckMembers(model.id, unknown))
        }
    }
    val outcomes = model.outcomes.associate { it.roomId to it.problem }
    LaunchedEffect(outcomes) {
        picked = picked.filter { outcomes[it] != null || it !in outcomes }
    }
    val allowed = model.rights.allows(RoomRights::invite)
    ListPane(
        "Invite people to ${state.placeName(model.id)}",
        back,
        actions = {
            if (allowed) {
                Button(
                    if (picked.isEmpty()) "Invite" else "Invite ${picked.size}",
                    { state.client.server(ServerCommand.Invite(model.id, picked)) },
                    kind = ButtonKind.Primary,
                    enabled = picked.isNotEmpty(),
                )
            }
        },
        top = {
            if (allowed) {
                Field(
                    input,
                    "Search by name or user ID",
                    Modifier.padding(Sizes.FieldPadding),
                    keyboard = Keyboards.Search,
                    icon = Icons.Search,
                )
            }
        },
    ) {
        item("note") { InviteNote(state, model, typed, allowed) }
        if (!allowed) {
            return@ListPane
        }
        items(people, { it.userId }) { person ->
            val blocked = blockedLabel(model.known[person.userId])
            val checked = person.userId in picked
            val problem = outcomes[person.userId]
            ListRow(
                state.people.name(person.userId, person.name),
                detail = problem?.message ?: person.userId,
                enabled = blocked == null,
                onClick = {
                    if (blocked == null) {
                        picked = if (checked) picked - person.userId else picked + person.userId
                        if (!checked && wholeId(typed)) {
                            input.clearText()
                        }
                    }
                },
                leading = { Avatar(person.userId, person.avatar, Sizes.AvatarTimeline) },
            ) {
                if (blocked == null) {
                    CheckMark(checked)
                } else {
                    Line(blocked, style = LocalType.current.label, color = Palette.Muted)
                }
            }
        }
        if (people.isEmpty() && !isContact(typed)) {
            item("none") {
                Note(
                    if (typed.isEmpty()) {
                        "No suggestions yet. Type a full user ID like @name:example.org."
                    } else {
                        "No one matches \"$typed\". Type a full user ID like @name:example.org to invite someone new."
                    },
                )
            }
        }
    }
}

@Composable
private fun InviteNote(state: AppState, model: ManageModel, typed: String, allowed: Boolean) {
    val what = if (model.space) "space" else "room"
    val email = emailIn(typed)
    val phone = phoneNumber(typed)?.let { "+$it" }
    val accepted = state.settings.identity?.accepted == true
    val room = state.rooms.room(model.id)
    Column {
        if (allowed && room?.encrypted == true && room.newcomersReadHistory) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Note("People you invite can also read older messages of this room.", Modifier.weight(1f))
                if (model.rights.allows(RoomRights::setHistory)) {
                    Button("Change", {
                        model.part = Part.Overview
                        state.page = Page.RoomSettings(model.id)
                    })
                }
            }
        }
        when {
            !allowed -> Note(
                "You need a higher role to invite people to this $what. Ask an admin or moderator.",
            )
            email != null && accepted -> ActionRow(
                email,
                "Your identity server gets $email and sends the invite.",
                "Invite by email",
                { state.client.identity(IdentityCommand.InviteEmail(model.id, email)) },
            )
            phone != null && accepted -> ActionRow(
                phone,
                "Your identity server gets $phone and sends the invite.",
                "Invite by phone",
                { state.client.identity(IdentityCommand.InvitePhone(model.id, phone)) },
            )
            email != null || phone != null -> Note(
                "To invite someone by email address or phone number, set up an identity server first, under Being found in Settings.",
            )
            model.space && typed.isEmpty() ->
                Note("Invites to a space also cover its invite-only rooms.")
        }
    }
}

private fun candidates(state: AppState, typed: String, found: List<Person>): List<Person> {
    val own = state.rooms.view.own?.userId
    val direct = state.rooms.all.filter { it.isDirect && !it.invited }
        .mapNotNull { room -> room.directUser?.let { Person(it, room.name, room.avatar) } }
    val known = (direct + state.directory.known.sortedBy { it.name.lowercase() })
        .filter { person ->
            state.people.name(person.userId, person.name).contains(typed, ignoreCase = true) ||
                person.name.contains(typed, ignoreCase = true) ||
                person.userId.contains(typed, ignoreCase = true)
        }
    val exact = if (wholeId(typed)) {
        listOf(Person(typed, localPart(typed), null))
    } else {
        emptyList()
    }
    return (known + found + exact).distinctBy { it.userId }.filter { it.userId != own }
}

private fun blockedLabel(membership: Membership?) = when (membership) {
    null -> null
    Membership.JOINED -> "Member"
    Membership.INVITED -> "Invited"
    Membership.BANNED -> "Banned"
    Membership.KNOCKING -> "Asked to join"
}
