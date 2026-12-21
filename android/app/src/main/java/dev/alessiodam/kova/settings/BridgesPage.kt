package dev.alessiodam.kova.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import dev.alessiodam.kova.core.Bridge
import dev.alessiodam.kova.core.BridgeCommand
import dev.alessiodam.kova.core.BridgeLogin
import dev.alessiodam.kova.core.BridgeState
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.ui.Note

@Composable
fun BridgesPage(state: AppState, onBack: () -> Unit) {
    LaunchedEffect(Unit) { state.client.bridges(BridgeCommand.Load) }
    SettingsPage(
        "Other chat apps",
        "Read and answer your chats from other apps in Kova.",
        onBack,
    ) {
        val bridges = state.settings.bridges.known
        when {
            bridges == null -> Note("Loading the apps you can connect")
            bridges.isEmpty() -> Note(
                "Kova doesn't know a way to connect other apps on your homeserver. It works with an account on unredacted.org.",
            )
            else -> {
                Note(
                    "Your homeserver makes the connection. Its admins could read what passes through it, also in encrypted rooms.",
                )
                Group("Apps") { bridges.forEach { BridgeRows(state, it) } }
            }
        }
    }
}

@Composable
private fun BridgeRows(state: AppState, bridge: Bridge) {
    val hint = when (val now = bridge.state) {
        is BridgeState.Connected -> {
            now.value.forEach { login ->
                ActionRow(bridge.name, loginText(login), "Disconnect", {
                    state.client.bridges(BridgeCommand.Disconnect(bridge.network, login.id))
                }, danger = true)
            }
            return
        }
        BridgeState.Checking -> "Checking the connection."
        BridgeState.Disconnected -> "Not connected."
        BridgeState.NoAnswer -> "The bridge doesn't answer right now. Try again later."
    }
    ActionRow(bridge.name, hint, "Connect", { state.settings.bridges.open(bridge) })
}

fun loginText(login: BridgeLogin): String = when {
    !login.works -> "The connection is broken. Disconnect it and connect again."
    login.name.isEmpty() -> "Connected."
    else -> "Connected as ${login.name}."
}
