import KovaCore
import SwiftUI

struct AddressesPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void
    @State private var input = ""

    var body: some View {
        SettingsPage(
            "Addresses",
            hint: "People use an address like #general:example.org to find this \(model.space ? "space" : "room").",
            onBack: back
        ) {
            if let addresses = model.addresses {
                list(addresses)
            } else {
                Note("Loading the addresses.")
            }
        }
    }

    @ViewBuilder private func list(_ addresses: Addresses) -> some View {
        let client = state.client
        let editable = state.may(\.setAddresses, in: model.id)
        let others = addresses.other.filter { $0 != addresses.main }
        if addresses.main == nil && others.isEmpty {
            Note("No address yet. Without one, people join by invite or link.")
        }
        if let main = addresses.main {
            ListRow(main, detail: "Main address", trailing: {
                if editable { IconButton(Icons.close, "Remove \(main)") { remove(main) } }
            })
        }
        ForEach(others, id: \.self) { address in
            ListRow(address, trailing: {
                if editable {
                    KovaButton("Make main", kind: .quiet) {
                        client.room(command: .setMainAddress(roomId: model.id, address: address))
                    }
                    IconButton(Icons.close, "Remove \(address)") { remove(address) }
                }
            })
        }
        if editable {
            SettingsGroup("Add an address") {
                Field(text: $input, "general", keyboard: .url, onDone: add, trailing: {
                    KovaButton("Add", onClick: add)
                })
            }
        }
        SettingsGroup("Directory") {
            SwitchRow(
                editable ? "Show in the room directory of your homeserver" : "Room directory of your homeserver",
                on: addresses.listed, allowed: editable, states: ("Listed", "Not listed")
            ) {
                client.room(command: .setListed(roomId: model.id, listed: $0))
            }
        }
    }

    private func remove(_ address: String) {
        state.client.room(command: .removeAddress(roomId: model.id, address: address))
    }

    private func add() {
        let typed = input.trimmingCharacters(in: .whitespacesAndNewlines).drop { $0 == "#" }
        let name = String(typed.prefix { $0 != ":" })
        guard !name.isEmpty else { return }
        state.client.room(command: .addAddress(roomId: model.id, name: name))
        input = ""
    }
}

struct HomeserversPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void
    @State private var input = ""

    var body: some View {
        SettingsPage(
            "Homeservers",
            hint: "Which homeservers can take part in this \(model.space ? "space" : "room").",
            onBack: back
        ) {
            if let access = model.access {
                list(access)
            } else {
                Note("Loading the list.")
            }
        }
    }

    private var own: String {
        let userId = state.rooms.view.own?.userId ?? ""
        return userId.firstIndex(of: ":").map { String(userId[userId.index(after: $0)...]) } ?? userId
    }

    @ViewBuilder private func list(_ access: ServerAccess) -> some View {
        let editable = state.may(\.setServerAccess, in: model.id)
        Servers(title: "Blocked homeservers", servers: access.denied, empty: "No homeserver is blocked.", removable: { _ in editable }) {
            save(access.without($0, allow: false))
        }
        Servers(
            title: "Allowed homeservers",
            servers: access.forEveryone ? [] : access.allowed,
            empty: "Every homeserver that is not blocked.",
            removable: { editable && ($0 != own || access.allowed.count == 1) }
        ) { save(access.without($0, allow: true)) }
        if editable {
            SettingsGroup("Add a homeserver") {
                Field(text: $input, "example.org or *.example.org", keyboard: .url)
                ActionRow("Block", detail: "It can't take part here.", action: "Block") { add(access, allow: false) }
                ActionRow(
                    "Allow only",
                    detail: "Everyone else is shut out. Your own homeserver stays on the list.",
                    action: "Allow only"
                ) { add(access, allow: true) }
            }
        }
        SettingsGroup("More") {
            SwitchRow(
                editable ? "Allow homeservers that only have an IP address" : "Homeservers that only have an IP address",
                on: access.allowIpAddresses, allowed: editable, states: ("Allowed", "Not allowed")
            ) {
                var next = access
                next.allowIpAddresses = $0
                save(next)
            }
        }
    }

    private func save(_ next: ServerAccess) {
        state.client.room(command: .setServerAccess(roomId: model.id, access: next))
    }

    private func add(_ access: ServerAccess, allow: Bool) {
        guard let next = access.with(input, allow: allow, own: own) else {
            state.toasts.error("Enter a homeserver, like example.org or *.example.org.")
            return
        }
        save(next)
        input = ""
    }
}

private struct Servers: View {
    let title: String
    let servers: [String]
    let empty: String
    let removable: (String) -> Bool
    let onRemove: (String) -> Void

    var body: some View {
        SettingsGroup(title) {
            if servers.isEmpty { Note(empty) }
            ForEach(servers, id: \.self) { server in
                ListRow(server, trailing: {
                    if removable(server) { IconButton(Icons.close, "Remove \(server)") { onRemove(server) } }
                })
            }
        }
    }
}

struct PolicyServerPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void
    @State private var input = ""

    var body: some View {
        let editable = state.may(\.setPolicyServer, in: model.id)
        SettingsPage(
            "Policy server",
            hint: "It checks each new message for spam and abuse, so it sees every message of this room.",
            onBack: back
        ) {
            switch model.policyServer {
            case nil: Note("Loading the policy server.")
            case .some(let server?):
                ListRow(server, trailing: {
                    if editable { IconButton(Icons.close, "Remove \(server)") { set(nil) } }
                })
            case .some(nil):
                Note("This room has no policy server.")
                if editable, state.features.policyServers {
                    Field(text: $input, "example.org", keyboard: .url, onDone: use, trailing: {
                        KovaButton("Use", onClick: use)
                    })
                    Note("An account of that server has to be in this room first.")
                }
            }
        }
    }

    private func use() {
        guard !input.trimmed.isEmpty else { return }
        set(input.trimmed)
        input = ""
    }

    private func set(_ server: String?) {
        state.client.room(command: .setPolicyServer(roomId: model.id, server: server))
    }
}
