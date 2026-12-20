package dev.alessiodam.kova.login

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.SecretField
import dev.alessiodam.kova.ui.Text

private const val WEB_PREFIX = "https://"

@Composable
fun UnlockScreen(client: ClientInterface, refusals: Int) {
    val password = rememberTextFieldState()
    var opening by remember { mutableStateOf(false) }
    var forgetting by remember { mutableStateOf(false) }
    LaunchedEffect(refusals) {
        opening = false
        password.clearText()
    }
    BackHandler(enabled = forgetting) { forgetting = false }
    AuthPage {
        if (forgetting) {
            PageIntro(
                "Forgot your app password?",
                "Nobody can recover this password. You can remove the saved logins from this phone and log in again. Your account and its messages stay on your homeserver. You need your recovery key or another device to read encrypted ones.",
            )
            Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
                Button(
                    "Remove the logins",
                    {
                        client.forgetLockedStorage()
                        forgetting = false
                        opening = true
                    },
                    kind = ButtonKind.Danger,
                )
                Button("Go back", { forgetting = false }, kind = ButtonKind.Quiet)
            }
            return@AuthPage
        }
        val unlock = {
            if (!opening && password.text.isNotEmpty()) {
                opening = true
                client.unlockStorage(password.text.toString())
            }
        }
        PageIntro("Kova is locked", "Enter your app password to open your account.")
        SecretField(password, "App password", onDone = unlock)
        if (refusals > 0 && !opening) {
            Problem("That is not the right password. Try again.")
        }
        Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
            Button(
                if (opening) "Opening" else "Unlock",
                unlock,
                kind = ButtonKind.Primary,
                enabled = !opening,
            )
            if (!opening) {
                Button("Forgot it", { forgetting = true }, kind = ButtonKind.Quiet)
            }
        }
    }
}

@Composable
fun LockedAccountScreen(contacts: List<String>, onLogOut: () -> Unit) {
    AuthPage {
        PageIntro(
            "This account is locked",
            "The admin of your homeserver locked it. Ask them why, and how to get it back. Kova checks again by itself.",
        )
        if (contacts.isNotEmpty()) {
            Labeled("Homeserver contacts") {
                contacts.forEach { ContactLine(it) }
            }
        }
        Button("Log out", onLogOut, kind = ButtonKind.Danger)
    }
}

@Composable
private fun ContactLine(line: String) {
    if (line.startsWith(WEB_PREFIX)) {
        PageLink(line, line)
    } else {
        Text(line)
    }
}
