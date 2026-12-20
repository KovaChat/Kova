package dev.alessiodam.kova.security

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.QrLoginCommand
import dev.alessiodam.kova.core.QrLoginEvent
import dev.alessiodam.kova.core.SecurityCommand
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Prompt
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.Text

private class Words(val title: String, val hint: String)

private fun words(step: QrLoginEvent, joins: Boolean) = when (step) {
    is QrLoginEvent.Code -> if (joins) {
        Words(
            "Log in with another device",
            "On a device where you are logged in, open its settings, choose to link a new device and scan this code.",
        )
    } else {
        Words(
            "Log in on another device",
            "Open Kova or Element X on the new device, choose to log in with a QR code and scan this code.",
        )
    }
    QrLoginEvent.EnterCheckCode -> Words(
        "Enter the number",
        "The other device shows two digits. They prove that nobody is between the two.",
    )
    is QrLoginEvent.ShowCheckCode ->
        Words("Compare the number", "Enter these two digits on the other device.")
    is QrLoginEvent.Approve -> Words(
        "Approve in your browser",
        "Your homeserver asks if the new device may log in. If the page wants a code, enter the one the new device shows. Then continue here.",
    )
    is QrLoginEvent.UserCode -> Words(
        "Approve on the other device",
        "A page opens in the browser there. Enter this code if it asks for one.",
    )
    QrLoginEvent.MovingKeys ->
        Words("Connecting", "Keep both devices open. This takes a few seconds.")
    QrLoginEvent.Done -> Words(
        "The other device is logged in",
        "It is verified and can read your encrypted messages.",
    )
    is QrLoginEvent.Failed -> Words("That didn't work", step.value.message)
}

@Composable
fun QrLoginPrompt(state: AppState, step: QrLoginEvent, joins: Boolean) {
    val client = state.client
    val input = rememberTextFieldState()
    val words = words(step, joins)
    val ended = step == QrLoginEvent.Done || step is QrLoginEvent.Failed
    val close = {
        if (!ended) {
            if (joins) client.cancelLogin() else client.qrLogin(QrLoginCommand.Cancel)
        }
        if (step == QrLoginEvent.Done) {
            client.security(SecurityCommand.LoadDevices)
        }
        state.settings.qr = null
    }
    val goOn = { command: QrLoginCommand ->
        client.qrLogin(command)
        state.settings.qr = QrLoginEvent.MovingKeys
    }
    val digits = input.trimmed().toUByteOrNull()
    Prompt(
        words.title,
        when {
            step == QrLoginEvent.EnterCheckCode || step is QrLoginEvent.Approve -> "Continue"
            ended -> "Close"
            else -> "Cancel"
        },
        {
            when {
                step == QrLoginEvent.EnterCheckCode ->
                    digits?.let { goOn(QrLoginCommand.EnterCheckCode(it)) }
                step is QrLoginEvent.Approve -> goOn(QrLoginCommand.Continue)
                else -> close()
            }
        },
        close,
        hint = words.hint,
        cancel = if (step == QrLoginEvent.EnterCheckCode || step is QrLoginEvent.Approve) {
            "Cancel"
        } else {
            null
        },
        plain = step != QrLoginEvent.EnterCheckCode && step !is QrLoginEvent.Approve,
    ) {
        Column(
            Modifier.fillMaxWidth(),
            Arrangement.spacedBy(Sizes.Gap),
            Alignment.CenterHorizontally,
        ) {
            when (step) {
                is QrLoginEvent.Code -> QrCode(step.value)
                QrLoginEvent.EnterCheckCode -> Field(input, "00", keyboard = Keyboards.Number)
                is QrLoginEvent.ShowCheckCode -> Text(step.value, style = LocalType.current.page)
                is QrLoginEvent.UserCode -> Text(step.value, style = LocalType.current.page)
                QrLoginEvent.MovingKeys -> Spinner()
                else -> Unit
            }
        }
    }
}

@Composable
fun QrScanPrompt(hint: String, onFound: (ByteArray) -> Unit, onClose: () -> Unit) {
    Prompt("Scan a QR code", "Cancel", onClose, onClose, hint = hint, cancel = null, plain = true) {
        Scanner({
            onClose()
            onFound(it)
        })
    }
}
