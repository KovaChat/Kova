package dev.alessiodam.kova.settings

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.localPart
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.contactLines
import dev.alessiodam.kova.core.AccountCommand
import dev.alessiodam.kova.core.AccountInfo
import dev.alessiodam.kova.core.AccountPage as BrowserPage
import dev.alessiodam.kova.core.Contact
import dev.alessiodam.kova.core.ContactKind
import dev.alessiodam.kova.core.StorageProtection
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.switchAccount
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.SwitchRow

fun contactText(contact: Contact) = when (contact.kind) {
    ContactKind.EMAIL -> contact.address
    ContactKind.PHONE -> "+" + contact.address.trimStart('+')
}

@Composable
fun AccountsPage(state: AppState, back: () -> Unit) {
    SettingsPage(
        "Accounts",
        "The Matrix accounts logged in on this phone. Switching keeps every account logged in.",
        back,
    ) {
        Group("Logged in") {
            state.settings.accounts.forEach { account ->
                AccountRow(state, account) { state.switchAccount(account.id) }
            }
        }
        Group("Add another") {
            ActionRow(
                "Add an account",
                "Log in to another Matrix account, on any homeserver.",
                "Add",
                { state.addAccount() },
            )
        }
        AppPassword(state)
    }
}

@Composable
private fun AccountRow(state: AppState, account: AccountInfo, onSwitch: () -> Unit) {
    val own = state.rooms.view.own?.takeIf { it.userId == account.userId }
    ListRow(
        own?.name ?: account.name ?: localPart(account.userId),
        detail = account.userId,
        leading = { Avatar(account.userId, own?.avatar ?: account.avatar, Sizes.AvatarTimeline) },
    ) {
        if (account.id == state.settings.active) {
            Line("Current", style = LocalType.current.label, color = Palette.Muted)
        } else {
            Button("Switch", onSwitch)
        }
    }
}

@Composable
fun AccountsSheet(state: AppState, onClosed: () -> Unit) = Sheet(onClosed, title = "Accounts") { sheet ->
    state.settings.accounts.forEach { account ->
        AccountRow(state, account) { sheet.close { state.switchAccount(account.id) } }
    }
    MenuRow(Icons.Add, "Add an account", { sheet.close(state::addAccount) })
}

@Composable
private fun AppPassword(state: AppState) {
    val protection = state.settings.protection
    if (protection == null || protection == StorageProtection.KEYRING) {
        return
    }
    val on = protection == StorageProtection.PASSWORD
    val choose = {
        state.overlay = Overlay.Asked(
            Form(
                "Choose an app password",
                "You enter it each time Kova starts. If you forget it, you have to log in again.",
                "Save",
                listOf(Input("App password", true), Input("App password again", true)),
                repeats = true,
            ) { values, _ -> state.client.protectStorage(values[0]) },
        )
    }
    Group("App password") {
        SwitchRow("Ask for a password when Kova starts", on, { wanted ->
            if (wanted) {
                choose()
            } else {
                state.overlay = Overlay.Confirm(
                    "Remove the app password?",
                    "Remove",
                    "Your login is then only protected by the key store of your phone.",
                    danger = true,
                ) { state.client.protectStorage(null) }
            }
        })
        if (on) {
            ActionRow(
                "Change the app password",
                "The new one counts from the next start.",
                "Change",
                choose,
            )
        }
    }
}

@Composable
fun AccountPage(state: AppState, back: () -> Unit) {
    val details = state.settings.details
    val client = state.client
    val ask = { form: Form -> state.overlay = Overlay.Asked(form) }
    SettingsPage(
        "Login and contact",
        "Your login, how to reach you, and who can invite you.",
        back,
    ) {
        if (details == null) {
            Note("Asking your homeserver what you can change.")
            return@SettingsPage
        }
        val open = { page: BrowserPage -> client.account(AccountCommand.OpenPage(page)) }
        Group("Login") {
            when {
                details.managedInBrowser -> ActionRow(
                    "Password and login",
                    "Your homeserver handles these on its own page.",
                    "Open in browser",
                    { open(BrowserPage.PROFILE) },
                )
                details.canChangePassword -> ActionRow(
                    "Password",
                    "Changing it can log out your other devices.",
                    "Change password",
                    { ask(passwordForm(state)) },
                )
                else -> Note("Your homeserver does not let you change the password.")
            }
        }
        if (details.canChangeContacts || details.contacts.isNotEmpty()) {
            Contacts(state, details.contacts, details.canChangeContacts)
        }
        Group("Invites") {
            SwitchRow(
                "Block all invites",
                details.invitesBlocked,
                { client.account(AccountCommand.SetInvitesBlocked(it)) },
                detail = "Nobody can invite you to rooms or spaces, and your homeserver turns them away.",
            )
        }
        val lines = contactLines(state.support)
        if (lines.isNotEmpty()) {
            Group("Homeserver contacts") { lines.forEach { Note(it) } }
        }
        Group("Leaving") {
            ActionRow(
                "Log out everywhere",
                "Ends every session of this account, this one too.",
                "Log out everywhere",
                {
                    state.overlay = Overlay.Confirm(
                        "Log out everywhere?",
                        "Log out everywhere",
                        "All your devices are logged out, this one too. Make sure you have your recovery key, or you lose your encrypted messages.",
                        danger = true,
                    ) { client.logoutEverywhere() }
                },
                danger = true,
            )
            if (details.managedInBrowser) {
                ActionRow(
                    "Deactivate account",
                    "Your homeserver handles this on its own page.",
                    "Open in browser",
                    { open(BrowserPage.DEACTIVATE) },
                )
            } else if (details.canDeactivate) {
                ActionRow(
                    "Deactivate account",
                    "Closes your account for good.",
                    "Deactivate",
                    { ask(deactivateForm(state)) },
                    danger = true,
                )
            }
        }
    }
}

@Composable
private fun Contacts(state: AppState, contacts: List<Contact>, editable: Boolean) {
    val client = state.client
    val country = rememberTextFieldState()
    Group("Email and phone") {
        if (contacts.isEmpty()) {
            Note("None yet. With an email address you can set a new password when you forget it.")
        }
        contacts.forEach { contact ->
            ActionRow(
                contactText(contact),
                if (contact.kind == ContactKind.EMAIL) "Email" else "Phone",
                "Remove",
                { client.account(AccountCommand.RemoveContact(contact)) },
            )
        }
        if (editable) {
            Note("Your homeserver sends a link to a new email address, and a code to a new phone number.")
            SaveField("Email address", {
                client.account(AccountCommand.AddEmail(it))
            }, accept = "Add email address", keyboard = Keyboards.Email)
            Spacer(Modifier.height(Sizes.Padding))
            Field(
                country,
                "Country, like BE",
                Modifier.padding(horizontal = Sizes.FieldPadding),
                keyboard = Keyboards.Url,
            )
            Spacer(Modifier.height(Sizes.Gap))
            SaveField("Phone number", {
                client.account(AccountCommand.AddPhone(country.trimmed(), it))
            }, accept = "Add phone number", keyboard = Keyboards.Phone) {
                if (country.trimmed().isEmpty()) "Enter the two letter code of the country first." else null
            }
        }
    }
}

private fun passwordForm(state: AppState) = Form(
    "Change your password",
    "Your homeserver asks for the current one next.",
    "Change password",
    listOf(Input("New password", true), Input("New password again", true)),
    option = "Log out all other devices",
    repeats = true,
) { values, option ->
    state.client.account(AccountCommand.ChangePassword(null, values[0], option))
}

private fun deactivateForm(state: AppState) = Form(
    "Deactivate your account?",
    "This can't be undone. You leave all rooms, and nobody can use this Matrix ID again.",
    "Deactivate",
    option = "Also hide my messages from people who join later",
    danger = true,
) { _, option -> state.client.account(AccountCommand.Deactivate(null, option)) }
