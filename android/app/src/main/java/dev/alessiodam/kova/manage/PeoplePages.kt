package dev.alessiodam.kova.manage

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.Member
import dev.alessiodam.kova.core.Membership
import dev.alessiodam.kova.core.Moderation
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.core.ServerMember
import dev.alessiodam.kova.core.canBan
import dev.alessiodam.kova.core.canKick
import dev.alessiodam.kova.core.canSetLevel
import dev.alessiodam.kova.members.MEMBER_PAGE
import dev.alessiodam.kova.members.roleName
import dev.alessiodam.kova.settings.Fact
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Ask
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.Sheet
import kotlinx.coroutines.delay

private const val SEARCH_DELAY_MS = 200L

@Composable
fun MembersPage(state: AppState, model: ManageModel, back: () -> Unit) {
    val input = rememberTextFieldState()
    var chosen by remember { mutableStateOf<Member?>(null) }
    val members = model.members
    LaunchedEffect(input.trimmed()) {
        if (input.trimmed().isNotEmpty()) {
            delay(SEARCH_DELAY_MS)
        }
        members.search(input.trimmed(), state.people.nicknames)
        members.show(0)
    }
    val query = input.trimmed()
    val ranked = model.ranked.sortedByDescending { it.powerLevel }.matching(state, query)
    ListPane(
        "Members",
        back,
        detail = "${ranked.size + members.others} people",
        actions = { InviteButton(state, model) },
        top = { SearchField(input) },
    ) {
        model.report?.let { report -> item { Report(report) { model.report = null } } }
        items(ranked, { it.userId }) { person ->
            val member = asMember(person)
            PersonRow(state, model, member) { chosen = member }
        }
        items(members.others, { it }) { position ->
            LaunchedEffect(position / MEMBER_PAGE) { members.show(position) }
            val member = members.pages[position / MEMBER_PAGE]?.getOrNull(position % MEMBER_PAGE)
            if (member == null) {
                ListRow("", leading = { Avatar("", null, Sizes.AvatarTimeline) })
            } else {
                if (ranked.none { it.userId == member.userId }) {
                    PersonRow(state, model, member) { chosen = member }
                }
            }
        }
    }
    chosen?.let { PersonSheet(state, model, it) { chosen = null } }
}

private fun asMember(person: ServerMember) = Member(
    person.userId,
    person.name,
    person.avatar,
    person.powerLevel,
    false,
    false,
)

@Composable
private fun SearchField(input: TextFieldState) = Field(
    input,
    "Search by name or user ID",
    Modifier.padding(Sizes.FieldPadding),
    keyboard = Keyboards.Search,
    icon = Icons.Search,
)

@Composable
private fun InviteButton(state: AppState, model: ManageModel) {
    if (model.rights.allows(RoomRights::invite)) {
        IconButton(Icons.AccountPlus, "Invite people", { state.page = Page.Invite(model.id, state.page) })
    }
}

@Composable
private fun PersonRow(
    state: AppState,
    model: ManageModel,
    member: Member,
    onClick: () -> Unit,
) = ListRow(
    state.people.name(member.userId, member.name),
    detail = member.userId,
    detailLines = 1,
    onClick = onClick,
    leading = { Avatar(member.userId, member.avatar, Sizes.AvatarTimeline) },
) {
    if (member.powerLevel != MEMBER_LEVEL) {
        Line(
            roleName(member.powerLevel, model.roles),
            style = LocalType.current.label,
            color = Palette.Muted,
        )
    }
}

@Composable
private fun PersonSheet(state: AppState, model: ManageModel, member: Member, onClosed: () -> Unit) {
    val roles = model.roles
    val own = member.userId == state.rooms.view.own?.userId
    val name = state.people.name(member.userId, member.name)
    val level = member.powerLevel
    val moderate = { moderation: Moderation ->
        state.overlay = Overlay.Reason(Ask.Moderate(model.id, member.userId, name, moderation))
    }
    Sheet(onClosed, title = name) { sheet ->
        MenuRow(Icons.Account, "Profile", {
            sheet.close {
                state.overlay = Overlay.Profile(member.userId, member.name, member.avatar)
            }
        })
        if (roles == null) {
            return@Sheet
        }
        SectionLabel("Role")
        val given = roles.options().filter { (option) -> canSetLevel(roles, level, own, option) }
        if (given.isEmpty()) {
            Fact(roleName(level, roles))
        }
        given.forEach { (option, title) ->
            val current = option == level || option == ADMIN_LEVEL && level > ADMIN_LEVEL
            RadioRow(title, current, {
                sheet.close {
                    if (!current) setLevel(state, model, member.userId, option, own)
                }
            })
        }
        if (!own && canKick(roles, level) && model.rights.allows(RoomRights::kick)) {
            MenuRow(Icons.AccountRemove, "Remove", {
                sheet.close { moderate(Moderation.KICK) }
            }, danger = true)
        }
        if (!own && canBan(roles, level) && model.rights.allows(RoomRights::ban)) {
            MenuRow(Icons.Ban, "Ban", { sheet.close { moderate(Moderation.BAN) } }, danger = true)
        }
    }
}

@Composable
fun WaitingPage(state: AppState, model: ManageModel, back: () -> Unit) {
    val input = rememberTextFieldState()
    val asking = model.people[Membership.KNOCKING].orEmpty().matching(state, input.trimmed())
    val invited = model.people[Membership.INVITED].orEmpty().matching(state, input.trimmed())
    val roles = model.roles
    val mayDecline = model.rights.allows(RoomRights::kick)
    val moderate = { person: ServerMember ->
        model.send(ServerCommand.Moderate(model.id, person.userId, Moderation.KICK, null),
        )
    }
    ListPane(
        "Invites",
        back,
        detail = "People who were invited and have not answered yet.",
        actions = { InviteButton(state, model) },
        top = { SearchField(input) },
    ) {
        if (asking.isEmpty() && invited.isEmpty()) {
            item { Note("No pending invites.") }
        }
        if (asking.isNotEmpty()) {
            item { SectionLabel("Asked to join") }
            items(asking, { it.userId }) { person ->
                WaitingRow(state, person, person.reason?.let { "Asks to join: $it" } ?: "Asks to join") {
                    if (mayDecline) {
                        Button("Decline", { moderate(person) }, kind = ButtonKind.Quiet)
                    }
                    if (model.rights.allows(RoomRights::invite)) {
                        Button("Let in", {
                            state.client.server(ServerCommand.Invite(model.id, listOf(person.userId)))
                        })
                    }
                }
            }
        }
        if (invited.isNotEmpty()) {
            item { SectionLabel("Invited") }
            items(invited, { it.userId }) { person ->
                WaitingRow(state, person, person.userId) {
                    if (mayDecline && (roles == null || person.powerLevel < roles.ownLevel)) {
                        Button("Withdraw", { moderate(person) })
                    }
                }
            }
        }
    }
}

@Composable
fun BansPage(state: AppState, model: ManageModel, back: () -> Unit) {
    val input = rememberTextFieldState()
    val banned = model.people[Membership.BANNED].orEmpty().matching(state, input.trimmed())
    val mayUnban = model.rights.allows(RoomRights::unban)
    ListPane(
        "Banned people",
        back,
        detail = "They can't join this ${if (model.space) "space" else "room"} until you unban them.",
        top = { SearchField(input) },
    ) {
        if (banned.isEmpty()) {
            item { Note("No one is banned.") }
        }
        items(banned, { it.userId }) { person ->
            WaitingRow(state, person, person.reason ?: "No reason given") {
                if (mayUnban) {
                    Button("Unban", {
                        model.send(ServerCommand.Moderate(model.id, person.userId, Moderation.UNBAN, null))
                    })
                }
            }
        }
    }
}

private fun List<ServerMember>.matching(state: AppState, query: String) = filter {
    state.people.name(it.userId, it.name).contains(query, ignoreCase = true) ||
        it.userId.contains(query, ignoreCase = true)
}

@Composable
private fun WaitingRow(
    state: AppState,
    person: ServerMember,
    detail: String,
    trailing: @Composable () -> Unit,
) = ListRow(
    state.people.name(person.userId, person.name),
    detail = detail,
    leading = { Avatar(person.userId, person.avatar, Sizes.AvatarTimeline) },
) { trailing() }
