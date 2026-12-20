import KovaCore
import SwiftUI

private let missed = "Email me about messages I missed"

func currentEmail(_ addresses: [EmailAddress], chosen: String?) -> EmailAddress? {
    addresses.first(where: \.on) ?? addresses.first { $0.address == chosen } ?? addresses.first
}

struct EmailsGroup: View {
    let state: AppState
    @State private var chosen: String?

    var body: some View {
        SettingsGroup("Emails") {
            if let addresses = state.settings.emails {
                if let current = currentEmail(addresses, chosen: chosen) {
                    rows(addresses, current)
                } else {
                    ActionRow(
                        missed,
                        detail: "Add an email address to your account first.",
                        action: "Add email address"
                    ) {
                        state.settings.section = .account
                        state.show(.asked(addEmailForm(state.client)))
                    }
                }
            } else {
                Note("Loading your email addresses")
            }
        }
        .task { state.client.emails(command: .load) }
    }

    @ViewBuilder private func rows(_ addresses: [EmailAddress], _ current: EmailAddress) -> some View {
        SwitchRow(missed, on: current.on, detail: "Your homeserver sends them to \(current.address).") { wanted in
            if wanted {
                ask(current.address)
            } else {
                state.client.emails(command: .set(address: current.address, on: false))
            }
        }
        if addresses.count > 1, !current.on {
            ForEach(addresses, id: \.address) { email in
                RadioRow(email.address, selected: email.address == current.address) { chosen = email.address }
            }
        }
    }

    private func ask(_ address: String) {
        state.show(
            .confirm(
                title: "Get emails about missed messages?",
                accept: "Turn on emails",
                hint: "Your homeserver sends them to \(address). They contain names, room names and the text of messages, so your email provider can read them. Messages from encrypted rooms only show up as \"Encrypted message\".",
                onAccept: { state.client.emails(command: .set(address: address, on: true)) }
            )
        )
    }
}
