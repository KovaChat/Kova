package dev.alessiodam.kova.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.core.Device
import dev.alessiodam.kova.core.QrLoginCommand
import dev.alessiodam.kova.core.SecurityCommand
import dev.alessiodam.kova.members.ago
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note

@Composable
fun SessionsPage(state: AppState, back: () -> Unit) {
    val model = state.settings
    SettingsPage(
        "Sessions",
        "The devices and apps where you are logged in. Log out the ones you don't know.",
        back,
    ) {
        if (model.qrOffered || state.features.loginCodes) {
            Group("Another device") {
                if (model.qrOffered) {
                    Note("Log in a new device with Kova or Element X. It is logged in and verified in one go.")
                    Row(
                        Modifier.padding(Sizes.FieldPadding),
                        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
                    ) {
                        Button("Show the code", { state.client.qrLogin(QrLoginCommand.ShowCode) })
                        Button("Scan its code", { state.overlay = Overlay.ScanToLink })
                    }
                }
                LoginCodeRows(state)
            }
        }
        Group("Logged in") {
            val devices = model.devices
            when {
                devices == null -> Note("Loading your sessions")
                devices.isEmpty() -> Note("No sessions found.")
                else -> devices.sortedByDescending { it.current }.forEach { Session(state, it) }
            }
        }
    }
}

@Composable
private fun Session(state: AppState, device: Device) {
    var open by remember(device.id) { mutableStateOf(false) }
    val seen = device.lastSeenMs
        ?.let { "last seen " + ago(it.toLong(), System.currentTimeMillis()) }
        ?: "never seen online"
    val address = device.lastSeenIp?.removePrefix("::ffff:")?.let { " from $it" }.orEmpty()
    ListRow(
        if (device.current) "${device.name} (this device)" else device.name,
        detail = "$seen$address, ${device.id}",
        onClick = { open = !open },
        leading = {
            Glyph(
                if (device.verified) Icons.ShieldCheck else Icons.ShieldAlert,
                color = if (device.verified) Palette.TextSecondary else Palette.Error,
                label = if (device.verified) "Verified" else "Not verified",
            )
        },
    )
    if (!open) {
        return
    }
    SaveField("Session name", { name ->
        state.client.security(SecurityCommand.RenameDevice(device.id, name))
        state.client.security(SecurityCommand.LoadDevices)
    }, given = device.name)
    Note("People you talk to can see session names, so leave private details out.")
    Row(
        Modifier.padding(horizontal = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        if (!device.current) {
            if (!device.verified) {
                Button("Verify", {
                    state.client.security(SecurityCommand.VerifyOwnDevice(device.id))
                })
            }
            Button("Log out", {
                state.overlay = Overlay.Confirm(
                    "Log out ${device.name}?",
                    "Log out",
                    "That device needs to log in again to see your messages.",
                    danger = true,
                ) { state.client.security(SecurityCommand.SignOut(device.id, null)) }
            }, kind = ButtonKind.Danger)
        }
    }
}
