package dev.alessiodam.kova.chat

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Moderation
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.state.Ask
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.SheetForm

private class AskText(val title: String, val accept: String, val hint: String)

private fun textOf(ask: Ask) = when (ask) {
    is Ask.Delete -> AskText(
        "Delete this message?",
        "Delete",
        "It is deleted for everyone, and this can't be undone.",
    )
    is Ask.Report -> AskText(
        "Report ${ask.name}?",
        "Report",
        "The report goes to the admins of your homeserver, with the reason you give.",
    )
    is Ask.Moderate -> when (ask.moderation) {
        Moderation.BAN -> AskText(
            "Ban ${ask.name}?",
            "Ban",
            "They can't join again until someone unbans them.",
        )
        else -> AskText(
            "Remove ${ask.name}?",
            "Remove",
            "They can join again if the room is open to them or someone invites them.",
        )
    }
}

@Composable
fun ReasonForm(ask: Ask, client: ClientInterface, onClosed: () -> Unit) {
    val input = rememberTextFieldState()
    val text = textOf(ask)
    val reason = input.trimmed()
    val needed = ask is Ask.Report
    val send = {
        val optional = reason.ifEmpty { null }
        when (ask) {
            is Ask.Delete -> client.redact(ask.id, optional)
            is Ask.Report -> client.room(RoomCommand.Report(ask.target, reason))
            is Ask.Moderate -> client.server(
                ServerCommand.Moderate(ask.roomId, ask.userId, ask.moderation, optional),
            )
        }
    }
    SheetForm(
        text.title,
        text.accept,
        { it.close(send) },
        onClosed,
        hint = text.hint,
        danger = true,
        enabled = !needed || reason.isNotEmpty(),
    ) {
        Field(
            input,
            if (needed) "What is wrong?" else "Reason, if you want to give one",
        )
    }
}

@Composable
fun NicknameForm(
    name: String,
    nickname: String?,
    onSave: (String?) -> Unit,
    onClosed: () -> Unit,
) {
    val input = rememberTextFieldState(nickname.orEmpty())
    SheetForm(
        "Nickname for $name",
        "Save",
        { sheet -> sheet.close { onSave(input.trimmed().ifEmpty { null }) } },
        onClosed,
        hint = "Only you see it, on all your devices.",
    ) { sheet ->
        Field(input, "Nickname")
        if (nickname != null) {
            MenuRow(Icons.Close, "Remove nickname", { sheet.close { onSave(null) } }, danger = true)
        }
    }
}

fun TextFieldState.trimmed() = text.toString().trim()
