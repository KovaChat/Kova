import KovaCore
import SwiftUI

struct BridgesPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        SettingsPage(
            "Other chat apps",
            hint: "Read and answer your chats from other apps in Kova.",
            onBack: back
        ) {
            if let bridges = state.settings.bridges.known {
                if bridges.isEmpty {
                    Note(
                        "Kova doesn't know a way to connect other apps on your homeserver. It works with an account on unredacted.org."
                    )
                } else {
                    Note(
                        "Your homeserver makes the connection. Its admins could read what passes through it, also in encrypted rooms."
                    )
                    SettingsGroup("Apps") {
                        ForEach(bridges, id: \.network) { BridgeRows(state: state, bridge: $0) }
                    }
                }
            } else {
                Note("Loading the apps you can connect")
            }
        }
        .task { state.client.bridges(command: .load) }
    }
}

private struct BridgeRows: View {
    let state: AppState
    let bridge: Bridge

    var body: some View {
        switch bridge.state {
        case .connected(let logins):
            ForEach(logins, id: \.id) { login in
                ActionRow(bridge.name, detail: loginText(login), action: "Disconnect", danger: true) {
                    state.client.bridges(command: .disconnect(network: bridge.network, loginId: login.id))
                }
            }
        case .checking: connect("Checking the connection.")
        case .disconnected: connect("Not connected.")
        case .noAnswer: connect("The bridge doesn't answer right now. Try again later.")
        }
    }

    private func connect(_ hint: String) -> some View {
        ActionRow(bridge.name, detail: hint, action: "Connect") { state.settings.bridges.open(bridge) }
    }
}

func loginText(_ login: BridgeLogin) -> String {
    if !login.works { return "The connection is broken. Disconnect it and connect again." }
    return login.name.isEmpty ? "Connected." : "Connected as \(login.name)."
}
