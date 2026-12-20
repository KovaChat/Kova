package dev.alessiodam.kova.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.EmailAddress
import dev.alessiodam.kova.core.EmailCommand
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.SwitchRow

private const val TITLE = "Email me about messages I missed"

fun emailShown(addresses: List<EmailAddress>, chosen: String?): EmailAddress? =
    addresses.firstOrNull { it.on }
        ?: addresses.firstOrNull { it.address == chosen }
        ?: addresses.firstOrNull()

@Composable
fun EmailRows(state: AppState, onAddAddress: () -> Unit) {
    val client = state.client
    var chosen by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { client.emails(EmailCommand.Load) }
    val addresses = state.settings.emails
    if (addresses == null) {
        Note("Loading your email addresses")
        return
    }
    val current = emailShown(addresses, chosen)
    if (current == null) {
        ActionRow(
            TITLE,
            "Add an email address to your account first.",
            "Add email address",
            onAddAddress,
        )
        return
    }
    val address = current.address
    SwitchRow(
        TITLE,
        current.on,
        { on ->
            if (on) {
                state.overlay = Overlay.Confirm(
                    "Get emails about missed messages?",
                    "Turn on emails",
                    "Your homeserver sends them to $address. They contain names, room names and the text of messages, so your email provider can read them. Messages from encrypted rooms only show up as \"Encrypted message\".",
                    danger = false,
                ) { client.emails(EmailCommand.Set(address, true)) }
            } else {
                client.emails(EmailCommand.Set(address, false))
            }
        },
        detail = "Your homeserver sends them to $address.",
    )
    if (addresses.size > 1 && !current.on) {
        addresses.forEach { email ->
            RadioRow(email.address, email.address == address, { chosen = email.address })
        }
    }
}
