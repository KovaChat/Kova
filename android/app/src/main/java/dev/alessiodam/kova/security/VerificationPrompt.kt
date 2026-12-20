package dev.alessiodam.kova.security

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.localPart
import dev.alessiodam.kova.core.SasEmoji
import dev.alessiodam.kova.core.SecurityCommand
import dev.alessiodam.kova.core.Verification
import dev.alessiodam.kova.core.VerificationStage
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Prompt
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.Text

private val EmojiWidth = 76.dp

@Composable
fun VerificationPrompt(state: AppState, verification: Verification) {
    val model = state.settings
    val client = state.client
    val id = verification.id
    val person = state.people.name(id.userId, localPart(id.userId))
    val title = if (verification.own) "Verify your devices" else "Verify $person (${id.userId})"
    val cancel = {
        client.security(SecurityCommand.Cancel(id))
        model.verification = null
    }
    val close = {
        client.security(SecurityCommand.LoadDevices)
        model.verification = null
    }
    val become = { stage: VerificationStage, command: SecurityCommand ->
        client.security(command)
        model.verification = verification.copy(stage = stage)
    }
    when (val stage = verification.stage) {
        is VerificationStage.Incoming -> Prompt(
            title,
            "Verify",
            { become(VerificationStage.Waiting, SecurityCommand.Accept(id)) },
            cancel,
            hint = if (verification.own) {
                "Your other device, ${stage.device ?: "another device"}, wants to verify."
            } else {
                "$person wants to verify you."
            },
            cancel = "Decline",
        )
        VerificationStage.Waiting -> Prompt(
            title,
            "Cancel",
            cancel,
            cancel,
            hint = if (verification.own) {
                "Open your other device and accept the request there."
            } else {
                "Waiting for them to accept the request."
            },
            cancel = null,
            plain = true,
        ) { Spinner() }
        is VerificationStage.Code, VerificationStage.Scan ->
            CodeStage(title, verification, cancel, { command, next -> become(next, command) })
        VerificationStage.CodeScanned -> Prompt(
            title,
            "Yes",
            { become(VerificationStage.Confirmed, SecurityCommand.Confirm(id)) },
            {
                val reason = "The scan didn't work, so nothing was verified."
                become(VerificationStage.Cancelled(reason), SecurityCommand.Mismatch(id))
            },
            hint = "Your code was scanned. Does the other device say that the scan worked?",
            cancel = "No",
        )
        is VerificationStage.Emoji -> Prompt(
            title,
            "They match",
            { become(VerificationStage.Confirmed, SecurityCommand.Confirm(id)) },
            {
                val reason = "The emoji didn't match, so nothing was verified."
                become(VerificationStage.Cancelled(reason), SecurityCommand.Mismatch(id))
            },
            hint = "Check that the other side shows the same emoji in the same order.",
            cancel = "They don't match",
        ) { EmojiRow(stage.value) }
        VerificationStage.Confirmed -> Prompt(
            title,
            "Cancel",
            cancel,
            cancel,
            hint = "Waiting for the other side to confirm.",
            cancel = null,
            plain = true,
        ) { Spinner() }
        VerificationStage.Done -> Prompt(
            title,
            "Done",
            close,
            close,
            hint = if (verification.own) {
                "Your devices are verified. Your encrypted messages unlock in a moment."
            } else {
                "They are verified."
            },
            cancel = null,
            plain = true,
        )
        is VerificationStage.Cancelled -> Prompt(
            title,
            "Close",
            close,
            close,
            hint = "Verification didn't finish.",
            error = stage.value,
            cancel = null,
            plain = true,
        )
    }
}

@Composable
private fun CodeStage(
    title: String,
    verification: Verification,
    cancel: () -> Unit,
    become: (SecurityCommand, VerificationStage) -> Unit,
) {
    var scanning by remember { mutableStateOf(false) }
    val id = verification.id
    val image = (verification.stage as? VerificationStage.Code)?.value
    Prompt(
        title,
        "Compare emoji",
        { become(SecurityCommand.UseEmoji(id), VerificationStage.Waiting) },
        cancel,
        hint = when {
            scanning -> "Show the code on the other device, then scan it here."
            image != null -> "Scan this code with the other device."
            else -> "Scan the code of the other device, or compare emoji."
        },
    ) {
        Centered {
            if (scanning) {
                Scanner({
                    become(SecurityCommand.ScanCode(id, it), VerificationStage.Confirmed)
                })
            } else {
                image?.let { QrCode(it) }
            }
            if (verification.canScan) {
                Button(
                    if (scanning) "Show my code" else "Scan their code",
                    { scanning = !scanning },
                )
            }
        }
    }
}

@Composable
private fun Centered(content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        horizontalAlignment = Alignment.CenterHorizontally,
        content = content,
    )
}

@Composable
private fun EmojiRow(emoji: List<SasEmoji>) {
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.Center,
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        emoji.forEach {
            Column(Modifier.width(EmojiWidth), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(it.symbol, style = LocalType.current.page)
                Text(
                    it.name,
                    style = LocalType.current.small,
                    color = Palette.TextSecondary,
                    align = TextAlign.Center,
                )
            }
        }
    }
}
