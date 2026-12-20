package dev.alessiodam.kova.rooms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.PeekModel
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.JoinMode
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.core.PreviewAnswer
import dev.alessiodam.kova.core.RoomPreview
import dev.alessiodam.kova.core.RoomRelation
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.closeRoom
import dev.alessiodam.kova.state.openRoom
import dev.alessiodam.kova.state.openWhenJoined
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Prompt
import dev.alessiodam.kova.ui.SheetForm
import dev.alessiodam.kova.ui.SpaceTile
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.Text

enum class Step(val accept: String?, val note: String?) {
    Open("Open", null),
    Join("Join", null),
    Ask("Ask to join", "An admin or moderator has to let you in."),
    Withdraw("Withdraw request", "You asked to join. An admin or moderator answers it."),
    Banned(null, "You are banned from here."),
    Closed(null, "You need an invite to join."),
}

fun stepFor(preview: RoomPreview) = when (preview.relation) {
    RoomRelation.JOINED -> Step.Open
    RoomRelation.KNOCKED -> Step.Withdraw
    RoomRelation.BANNED -> Step.Banned
    RoomRelation.INVITED -> Step.Join
    else -> when (preview.join) {
        JoinMode.OPEN, JoinMode.SPACE_MEMBERS, JoinMode.UNKNOWN -> Step.Join
        JoinMode.KNOCK, JoinMode.SPACE_MEMBERS_OR_KNOCK -> Step.Ask
        JoinMode.INVITE -> Step.Closed
    }
}

@Composable
fun RoomCard(state: AppState, address: String, onClosed: () -> Unit) {
    val reason = rememberTextFieldState()
    val answer = state.card
    val preview = (answer as? PreviewAnswer.Loaded)?.value
    val step = preview?.let(::stepFor)
    val accept = step?.accept
    SheetForm(
        when (answer) {
            null -> "Looking for the room"
            is PreviewAnswer.Failed -> "Couldn't find this room"
            is PreviewAnswer.Loaded -> if (answer.value.isSpace) "Space" else "Room"
        },
        accept,
        { sheet ->
            if (preview != null && step != null) {
                sheet.close { take(state, preview, step, address, reason.trimmed().ifEmpty { null }) }
            }
        },
        onClosed,
        hint = (answer as? PreviewAnswer.Failed)?.problem?.message,
        danger = step == Step.Withdraw,
    ) { sheet ->
        when (answer) {
            null -> Spinner(Modifier.padding(vertical = Sizes.Padding))
            is PreviewAnswer.Failed -> Unit
            is PreviewAnswer.Loaded -> Preview(answer.value)
        }
        step?.note?.let { Text(it, style = LocalType.current.label) }
        if (preview != null && preview.canPeek && step != Step.Open) {
            Button("Look inside", {
                sheet.step {
                    val model = PeekModel(state.client, preview.id, state::failed)
                    state.overlay = Overlay.Peek(preview.name, model)
                }
            })
        }
        if (step == Step.Ask) {
            Field(reason, "Say who you are, if you want to")
        }
    }
}

private fun take(
    state: AppState,
    preview: RoomPreview,
    step: Step,
    address: String,
    reason: String?,
) {
    when (step) {
        Step.Open -> state.openWhenJoined(preview.id)
        Step.Join -> if (preview.relation == RoomRelation.INVITED) {
            state.openRoom(preview.id)
        } else {
            state.rooms.joinAddress(address)
        }
        Step.Ask -> state.client.changeMembership(MembershipChange.Knock(address, reason))
        Step.Withdraw -> state.client.changeMembership(MembershipChange.Leave(preview.id))
        Step.Banned, Step.Closed -> Unit
    }
}

@Composable
private fun Preview(preview: RoomPreview) {
    val members = if (preview.members == 1uL) "1 member" else "${preview.members} members"
    Row(
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (preview.isSpace) {
            SpaceTile(preview.name, preview.avatar, open = true)
        } else {
            Avatar(preview.id, preview.avatar, Sizes.AvatarRail)
        }
        Column {
            Text(preview.name, style = LocalType.current.strong, lines = 2)
            Text(
                listOfNotNull(preview.address, members).joinToString(),
                style = LocalType.current.label,
                color = Palette.Muted,
            )
        }
    }
    if (preview.topic.isNotEmpty()) {
        Text(preview.topic, lines = 8)
    }
}

@Composable
fun LeavePrompt(state: AppState, leaving: Overlay.Leave, onClose: () -> Unit) {
    val name = leaving.name
    Prompt(
        if (leaving.direct) "Close the conversation with $name?" else "Leave $name?",
        if (leaving.direct) "Close" else "Leave",
        {
            state.client.changeMembership(MembershipChange.Leave(leaving.id))
            if (state.chat?.room?.id == leaving.id) {
                state.closeRoom()
            }
            onClose()
        },
        onClose,
        hint = "You can join again later if the room is open to you.",
        danger = true,
    )
}
