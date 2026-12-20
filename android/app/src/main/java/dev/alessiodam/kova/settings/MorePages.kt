package dev.alessiodam.kova.settings

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.compose.copyForUpload
import dev.alessiodam.kova.core.AdminCommand
import dev.alessiodam.kova.core.AdminUser
import dev.alessiodam.kova.core.Contact
import dev.alessiodam.kova.core.ContactKind
import dev.alessiodam.kova.core.GifCommand
import dev.alessiodam.kova.core.IdentityCommand
import dev.alessiodam.kova.core.IdentityServer
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.openLink
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.SwitchRow
import dev.alessiodam.kova.ui.TextLink
import kotlinx.coroutines.launch

private const val SHARED =
    "If you agree, Kova logs in there with your Matrix ID. An email address or phone number is only sent when you publish it, or when you invite someone with it."

@Composable
fun IdentityPage(state: AppState, back: () -> Unit) {
    val server = state.settings.identity
    SettingsPage(
        "Being found",
        "An identity server lets people who know your email address or phone number find your Matrix ID.",
        back,
    ) {
        val address = server?.address
        when {
            address == null -> EnterServer(state)
            !server.accepted -> Terms(state, server, address)
            else -> {
                Group("Identity server") {
                    ActionRow(
                        address,
                        "Take back what you published before you disconnect. It stays there otherwise.",
                        "Disconnect",
                        { state.client.identity(IdentityCommand.Disconnect) },
                        danger = true,
                    )
                }
                Published(state, state.settings.details?.contacts.orEmpty())
            }
        }
    }
}

@Composable
private fun EnterServer(state: AppState) {
    val address = rememberTextFieldState()
    Group("Identity server") {
        Note("Kova uses none until you enter one here. Kova only reads its terms first. Nothing about you is sent.")
        val enter = {
            if (address.trimmed().isNotEmpty()) {
                state.client.identity(IdentityCommand.Enter(address.trimmed()))
            }
        }
        Field(address, "identity.example.org", keyboard = Keyboards.Url, onDone = enter)
        Button("Read the terms", enter, Modifier.padding(top = Sizes.Gap))
    }
}

@Composable
private fun Terms(state: AppState, server: IdentityServer, address: String) {
    var opened by remember(address) { mutableStateOf(emptySet<String>()) }
    val policies = server.policies
    Group("Use $address?") {
        Note(SHARED)
        policies.forEach { policy ->
            TextLink(policy.name, {
                opened = opened + policy.url
                state.openLink(policy.url)
            })
        }
        Note(
            if (policies.isEmpty()) {
                "This server has no terms to read."
            } else {
                "Read the documents above first."
            },
        )
        Row(
            Modifier.padding(Sizes.FieldPadding),
            horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
        ) {
            Button("No", { state.client.identity(IdentityCommand.Disconnect) })
            Button(
                if (policies.isEmpty()) "Use it" else "I agree",
                { state.client.identity(IdentityCommand.Accept) },
                kind = ButtonKind.Primary,
                enabled = policies.all { it.url in opened },
            )
        }
    }
}

@Composable
private fun Published(state: AppState, contacts: List<Contact>) {
    val client = state.client
    var publishing by remember { mutableStateOf<Contact?>(null) }
    Group("Your contacts") {
        Note("Publishing sends the email address or phone number itself to the identity server. Taking it back removes it there.")
        if (contacts.isEmpty()) {
            Note("Your account has no email address or phone number yet. Add one under Login and contact.")
        }
        contacts.forEach { contact ->
            ActionRow(contactText(contact), null, "Publish", {
                if (contact.kind == ContactKind.PHONE) {
                    publishing = contact.takeIf { it != publishing }
                } else {
                    client.identity(IdentityCommand.Publish(contact))
                }
            })
            if (publishing == contact) {
                Note("Your identity server gets the number itself and sends a code to it by text message. Use the two letter code of the country.")
                SaveField("Country, like BE", {
                    client.identity(IdentityCommand.PublishPhone(contact, it))
                    publishing = null
                }, accept = "Send the code", keyboard = Keyboards.Url)
            }
            Button(
                "Take back",
                { client.identity(IdentityCommand.Unpublish(contact)) },
                kind = ButtonKind.Quiet,
            )
        }
    }
}

@Composable
fun HomeserverPage(state: AppState, back: () -> Unit) {
    val user = rememberTextFieldState()
    SettingsPage("Homeserver", "Only admins of your homeserver see this page.", back) {
        SectionLabel("Accounts")
        ListRow("Look up an account", detail = "See where it was used last, and lock or suspend it.")
        val load = {
            if (user.trimmed().isNotEmpty()) {
                state.client.admin(AdminCommand.Load(user.trimmed()))
            }
        }
        Field(user, "@name:example.org", keyboard = Keyboards.Url, onDone = load) {
            Button("Look up", load)
        }
        state.settings.admin?.let { AdminRows(state, it) }
    }
}

@Composable
private fun AdminRows(state: AppState, user: AdminUser) {
    val client = state.client
    user.locked?.let { locked ->
        SwitchRow(
            "Lock ${user.userId}",
            locked,
            { client.admin(AdminCommand.SetLocked(user.userId, it)) },
            detail = "They are shut out until you unlock the account. Nothing is deleted.",
        )
    }
    user.suspended?.let { suspended ->
        SwitchRow(
            "Suspend ${user.userId}",
            suspended,
            { client.admin(AdminCommand.SetSuspended(user.userId, it)) },
            detail = "They can still read, but not send messages or change anything.",
        )
    }
    if (user.locked == null && user.suspended == null) {
        Note("Your homeserver can't lock or suspend accounts.")
    }
    ListRow(
        "Last seen, ${user.userId}",
        detail = user.connections.joinToString("\n") { connection ->
            val seen = connection.lastSeenMs?.let(state.clock::moment) ?: "Time unknown"
            seen + connection.ip?.removePrefix("::ffff:")?.let { " from $it" }.orEmpty()
        }.ifEmpty { "Never" },
    )
}

@Composable
fun GifLibraryGroup(state: AppState) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val importer = rememberLauncherForActivityResult(OpenDocument()) { address ->
        if (address != null) {
            scope.launch {
                copyForUpload(context, address)?.let {
                    state.client.gifs(GifCommand.Import(it))
                }
            }
        }
    }
    Group("Your library") {
        ActionRow(
            "Import from Discord",
            state.gifs.importing ?: "Takes over your favorite GIFs. You need Discord on a computer with Vencord.",
            "Import",
            { importer.launch(arrayOf("*/*")) },
        )
        ActionRow("Recent GIFs", "Forget the GIFs you sent.", "Clear", {
            state.client.gifs(GifCommand.ClearRecent)
        })
        ActionRow(
            "Delete all GIFs",
            "Removes all favorites, tags and recent GIFs.",
            "Delete",
            {
                state.overlay = Overlay.Confirm(
                    "Delete all GIFs?",
                    "Delete all",
                    "This removes all favorites, tags and recent GIFs from every account on this phone and from your other devices. GIFs you uploaded stay on your homeserver, because Matrix can't delete media from a client.",
                    danger = true,
                ) { state.client.gifs(GifCommand.DeleteAll) }
            },
            danger = true,
        )
    }
}
