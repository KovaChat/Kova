package dev.alessiodam.kova.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.localPart
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.rooms.InviteRow
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.LocalBlocks
import dev.alessiodam.kova.state.openRoom
import dev.alessiodam.kova.state.shownName
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListPane
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.SpaceTile
import dev.alessiodam.kova.ui.Text

@Composable
fun InvitesPage(state: AppState, onBack: () -> Unit) {
    val (direct, rooms) = state.rooms.view.navigation.invites.partition { it.room.direct }
    ListPane("Invites", onBack) {
        if (direct.isEmpty() && rooms.isEmpty()) {
            item("none") { Note("No invites right now.") }
        }
        listOf("Direct messages" to direct, "Rooms and spaces" to rooms).forEach { (title, shown) ->
            if (shown.isNotEmpty()) {
                item(title) { SectionLabel(title) }
                items(shown, { it.room.id }) { Invite(state, it) }
            }
        }
    }
}

@Composable
private fun Invite(state: AppState, invite: InviteRow) {
    val room = invite.room
    val from = invite.inviter?.let { shownName(it, localPart(it)) }
    val blocked = LocalBlocks.current?.let { blocks ->
        invite.inviter?.let(blocks::person) ?: blocks.room(room.id)
    }
    Column(
        Modifier.padding(Sizes.FieldPadding),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (state.rooms.room(room.id)?.isSpace == true) {
                SpaceTile(room.name, room.avatar, open = false)
            } else {
                Avatar(room.directUser ?: room.id, room.avatar, Sizes.AvatarRail)
            }
            Column {
                Text(room.name, style = LocalType.current.strong, lines = 2)
                Text(
                    if (from == null) invite.kind else "${invite.kind}, from $from",
                    style = LocalType.current.label,
                    color = Palette.Muted,
                )
            }
        }
        blocked?.let { Text(it, style = LocalType.current.label, color = Palette.Error) }
        if (room.id in state.rooms.view.joining) {
            Line("Joining", color = Palette.Muted)
            return@Column
        }
        Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
            Button("Accept", { state.openRoom(room.id) }, kind = ButtonKind.Primary)
            Button(
                "Decline",
                { state.client.changeMembership(MembershipChange.Leave(room.id)) },
            )
        }
    }
}
