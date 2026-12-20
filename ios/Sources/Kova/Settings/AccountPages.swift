import KovaCore
import SwiftUI

struct AccountsPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        let model = state.settings
        SettingsPage(
            "Accounts",
            hint: "The Matrix accounts logged in on this phone. Switching keeps every account logged in.",
            onBack: back
        ) {
            SettingsGroup("Logged in") {
                ForEach(model.accounts, id: \.id) { account in
                    ListRow(account.name ?? account.userId, detail: "\(account.userId) on \(account.homeserver)", leading: {
                        Avatar(account.userId, account.avatar, size: Sizes.avatarTimeline)
                    }, trailing: {
                        if account.id == model.active {
                            Line("Current", style: .label, color: Palette.muted)
                        } else {
                            KovaButton("Switch") { state.switchAccount(account.id) }
                        }
                    })
                }
            }
            SettingsGroup("Add another") {
                ActionRow(
                    "Add an account",
                    detail: "Log in to another Matrix account, on any homeserver.",
                    action: "Add"
                ) { state.addAccount() }
            }
            AppPassword(state: state)
        }
    }
}

private struct AppPassword: View {
    let state: AppState

    var body: some View {
        if let protection = state.settings.protection, protection != .keyring {
            let on = protection == .password
            SettingsGroup("App password") {
                SwitchRow("Ask for a password when Kova starts", on: on) { wanted in
                    if wanted {
                        choose()
                    } else {
                        state.show(
                            .confirm(
                                title: "Remove the app password?",
                                accept: "Remove",
                                hint: "Your login is then only protected by the key store of your phone.",
                                danger: true,
                                onAccept: { state.client.protectStorage(password: nil) }
                            )
                        )
                    }
                }
                if on {
                    ActionRow(
                        "Change the app password",
                        detail: "The new one counts from the next start.",
                        action: "Change",
                        onClick: choose
                    )
                }
            }
        }
    }

    private func choose() {
        state.show(
            .asked(
                AskedForm(
                    title: "Choose an app password",
                    hint: "You enter it each time Kova starts. If you forget it, you have to log in again.",
                    accept: "Save",
                    inputs: [
                        FormInput(label: "App password", secret: true),
                        FormInput(label: "App password again", secret: true),
                    ],
                    repeats: true
                ) { values, _ in state.client.protectStorage(password: values[0]) }
            )
        )
    }
}

struct AccountPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        SettingsPage(
            "Login and contact",
            hint: "Your login, how to reach you, and who can invite you.",
            onBack: back
        ) {
            if let details = state.settings.details {
                AccountDetailsView(state: state, details: details)
            } else {
                Note("Asking your homeserver what you can change.")
            }
        }
    }
}

private struct AccountDetailsView: View {
    let state: AppState
    let details: AccountDetails

    private var client: Client { state.client }

    var body: some View {
        SettingsGroup("Login") {
            if details.managedInBrowser {
                ActionRow(
                    "Password and login",
                    detail: "Your homeserver handles these on its own page.",
                    action: "Open in browser"
                ) { client.account(command: .openPage(value: .profile)) }
            } else if details.canChangePassword {
                ActionRow(
                    "Password",
                    detail: "Changing it can log out your other devices.",
                    action: "Change password"
                ) { state.show(.asked(passwordForm)) }
            } else {
                Note("Your homeserver does not let you change the password.")
            }
        }
        if details.canChangeContacts || !details.contacts.isEmpty {
            Contacts(state: state, contacts: details.contacts, editable: details.canChangeContacts)
        }
        SettingsGroup("Invites") {
            SwitchRow(
                "Block all invites",
                on: details.invitesBlocked,
                detail: "Nobody can invite you to rooms or spaces, and your homeserver turns them away."
            ) { client.account(command: .setInvitesBlocked(value: $0)) }
        }
        SettingsGroup("Leaving") {
            ActionRow(
                "Log out everywhere",
                detail: "Ends every session of this account, this one too.",
                action: "Log out everywhere",
                danger: true
            ) {
                state.show(
                    .confirm(
                        title: "Log out everywhere?",
                        accept: "Log out everywhere",
                        hint: "All your devices are logged out, this one too. Make sure you have your recovery key, or you lose your encrypted messages.",
                        danger: true,
                        onAccept: { client.logoutEverywhere() }
                    )
                )
            }
            if details.managedInBrowser {
                ActionRow(
                    "Deactivate account",
                    detail: "Your homeserver handles this on its own page.",
                    action: "Open in browser"
                ) { client.account(command: .openPage(value: .deactivate)) }
            } else if details.canDeactivate {
                ActionRow(
                    "Deactivate account",
                    detail: "Closes your account for good.",
                    action: "Deactivate",
                    danger: true
                ) { state.show(.asked(deactivateForm)) }
            }
        }
        let lines = contactLines(state.support)
        if !lines.isEmpty {
            SettingsGroup("Homeserver contacts") {
                ForEach(lines, id: \.self) { Note($0) }
            }
        }
    }

    private var passwordForm: AskedForm {
        AskedForm(
            title: "Change your password",
            hint: "Your homeserver asks for the current one next.",
            accept: "Change password",
            inputs: [
                FormInput(label: "New password", secret: true),
                FormInput(label: "New password again", secret: true),
            ],
            option: "Log out all other devices",
            repeats: true
        ) { values, option in
            client.account(
                command: .changePassword(current: nil, new: values[0], logOutDevices: option)
            )
        }
    }

    private var deactivateForm: AskedForm {
        AskedForm(
            title: "Deactivate your account?",
            hint: "This can't be undone. You leave all rooms, and nobody can use this Matrix ID again.",
            accept: "Deactivate",
            option: "Also hide my messages from people who join later",
            danger: true
        ) { _, option in client.account(command: .deactivate(password: nil, erase: option)) }
    }
}

func addEmailForm(_ client: Client) -> AskedForm {
    AskedForm(
        title: "Add an email address",
        hint: "Your homeserver sends a link to it. It helps you get back in when you forget your password.",
        accept: "Add",
        inputs: [FormInput(label: "Email address")]
    ) { values, _ in client.account(command: .addEmail(value: values[0])) }
}

private struct Contacts: View {
    let state: AppState
    let contacts: [Contact]
    let editable: Bool

    var body: some View {
        let client = state.client
        SettingsGroup("Email and phone") {
            if contacts.isEmpty {
                Note("None yet. With an email address you can set a new password when you forget it.")
            }
            ForEach(contacts, id: \.address) { contact in
                ActionRow(
                    contactText(contact),
                    detail: contact.kind == .email ? "Email" : "Phone",
                    action: "Remove"
                ) { client.account(command: .removeContact(value: contact)) }
            }
            if editable {
                KovaButton("Add email address", kind: .quiet) {
                    state.show(.asked(addEmailForm(client)))
                }
                KovaButton("Add phone number", kind: .quiet) {
                    state.show(
                        .asked(
                            AskedForm(
                                title: "Add a phone number",
                                hint: "Your homeserver sends a code to it by text message. Use the two letter code of the country.",
                                accept: "Add",
                                inputs: [FormInput(label: "Country, like BE"), FormInput(label: "Phone number")]
                            ) { values, _ in
                                client.account(command: .addPhone(country: values[0], number: values[1]))
                            }
                        )
                    )
                }
            }
        }
    }
}
