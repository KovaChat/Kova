import KovaCore
import SwiftUI

private let shared =
    "If you agree, Kova logs in there with your Matrix ID. An email address or phone number is only sent when you publish it, or when you invite someone by email."

struct IdentityPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        let server = state.settings.identity
        SettingsPage(
            "Being found",
            hint: "An identity server lets people who know your email address or phone number find your Matrix ID.",
            onBack: back
        ) {
            if let server, let address = server.address {
                if !server.accepted {
                    Terms(state: state, server: server, address: address).id(address)
                } else {
                    SettingsGroup("Identity server") {
                        ActionRow(
                            address,
                            detail: "Take back what you published before you disconnect. It stays there otherwise.",
                            action: "Disconnect",
                            danger: true
                        ) { state.client.identity(command: .disconnect) }
                    }
                    Published(state: state, contacts: state.settings.details?.contacts ?? [])
                }
            } else {
                EnterServer(state: state)
            }
        }
    }
}

private struct EnterServer: View {
    let state: AppState
    @State private var address = ""

    var body: some View {
        SettingsGroup("Identity server") {
            Note("Kova uses none until you enter one here.")
            ListRow("Address", detail: "Kova only reads its terms first. Nothing about you is sent.")
            Field(text: $address, "identity.example.org", keyboard: .url, onDone: enter)
            KovaButton("Read the terms", onClick: enter).padding(.top, Sizes.gap)
        }
    }

    private func enter() {
        if !address.trimmed.isEmpty { state.client.identity(command: .enter(value: address.trimmed)) }
    }
}

private struct Terms: View {
    let state: AppState
    let server: IdentityServer
    let address: String
    @State private var opened: Set<String> = []

    var body: some View {
        let policies = server.policies
        SettingsGroup("Use \(address)?") {
            Note(shared)
            ForEach(policies, id: \.url) { policy in
                TextLink(policy.name) {
                    opened.insert(policy.url)
                    state.openLink(policy.url)
                }
                .padding(.horizontal, Sizes.fieldPadding)
            }
            Note(policies.isEmpty ? "This server has no terms to read." : "Read the documents above first.")
            HStack(spacing: Sizes.gap) {
                KovaButton("No") { state.client.identity(command: .disconnect) }
                KovaButton(
                    policies.isEmpty ? "Use it" : "I agree",
                    kind: .primary,
                    enabled: policies.allSatisfy { opened.contains($0.url) }
                ) { state.client.identity(command: .accept) }
            }
            .padding(Sizes.fieldPadding)
        }
    }
}

private struct Published: View {
    let state: AppState
    let contacts: [Contact]

    var body: some View {
        let client = state.client
        SettingsGroup("Your contacts") {
            Note("Publishing sends the email address or phone number itself to the identity server. Taking it back removes it there.")
            if contacts.isEmpty {
                Note("Your account has no email address or phone number yet. Add one under Login and contact.")
            }
            ForEach(contacts, id: \.address) { contact in
                ActionRow(contactText(contact), detail: nil, action: "Publish") {
                    if contact.kind == .phone {
                        state.show(
                            .asked(
                                AskedForm(
                                    title: "Publish your phone number",
                                    hint: "Your identity server gets the number itself and sends a code to it by text message. Use the two letter code of the country.",
                                    accept: "Send the code",
                                    inputs: [FormInput(label: "Country, like BE")]
                                ) { values, _ in
                                    client.identity(command: .publishPhone(contact: contact, country: values[0]))
                                }
                            )
                        )
                    } else {
                        client.identity(command: .publish(value: contact))
                    }
                }
                KovaButton("Take back", kind: .quiet) {
                    client.identity(command: .unpublish(value: contact))
                }
            }
        }
    }
}

struct HomeserverPage: View {
    let state: AppState
    let back: () -> Void
    @State private var user = ""

    var body: some View {
        SettingsPage("Homeserver", hint: "Only admins of your homeserver see this page.", onBack: back) {
            SettingsGroup("Accounts") {
                ListRow("Look up an account", detail: "See where it was used last, and lock or suspend it.")
                Field(text: $user, "@name:example.org", keyboard: .url, onDone: load) {
                    KovaButton("Look up", onClick: load)
                }
                if let admin = state.settings.admin { AdminRows(state: state, user: admin) }
            }
        }
    }

    private func load() {
        if !user.trimmed.isEmpty { state.client.admin(command: .load(value: user.trimmed)) }
    }
}

private struct AdminRows: View {
    let state: AppState
    let user: AdminUser

    var body: some View {
        let client = state.client
        if let locked = user.locked {
            SwitchRow(
                "Lock \(user.userId)",
                on: locked,
                detail: "They are shut out until you unlock the account. Nothing is deleted."
            ) { client.admin(command: .setLocked(userId: user.userId, locked: $0)) }
        }
        if let suspended = user.suspended {
            SwitchRow(
                "Suspend \(user.userId)",
                on: suspended,
                detail: "They can still read, but not send messages or change anything."
            ) { client.admin(command: .setSuspended(userId: user.userId, suspended: $0)) }
        }
        if user.locked == nil && user.suspended == nil {
            Note("Your homeserver can't lock or suspend accounts.")
        }
        ListRow("Last seen, \(user.userId)", detail: seen)
    }

    private var seen: String {
        let lines = user.connections.map { connection in
            let time = connection.lastSeenMs.map(state.clock.moment) ?? "Time unknown"
            return time + (shownAddress(connection.ip).map { " from \($0)" } ?? "")
        }
        return lines.isEmpty ? "Never" : lines.joined(separator: "\n")
    }
}

struct GifLibraryGroup: View {
    let state: AppState
    @State private var importing = false

    var body: some View {
        SettingsGroup("Your library") {
            ActionRow(
                "Import from Discord",
                detail: state.gifs.importing ?? "Takes over your favorite GIFs. You need Discord on a computer with Vencord.",
                action: "Import"
            ) { importing = true }
            .disabled(state.gifs.importing != nil)
            ActionRow("Recent GIFs", detail: "Forget the GIFs you sent.", action: "Clear") {
                state.client.gifs(command: .clearRecent)
            }
            ActionRow(
                "Delete all GIFs",
                detail: "Removes all favorites, tags and recent GIFs.",
                action: "Delete",
                danger: true
            ) {
                state.show(
                    .confirm(
                        title: "Delete all GIFs?",
                        accept: "Delete all",
                        hint: "This removes all favorites, tags and recent GIFs from every account on this phone and from your other devices. GIFs you uploaded stay on your homeserver, because Matrix can't delete media from a client.",
                        danger: true,
                        onAccept: {
                            state.client.gifs(command: .deleteAll)
                            state.toasts.info("Deleted all GIFs.")
                        }
                    )
                )
            }
        }
        .uploadImporter($importing) { paths in
            guard let path = paths.first else { return }
            state.gifs.importLibrary(path)
        }
    }
}
