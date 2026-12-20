package dev.alessiodam.kith.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.alessiodam.kith.core.AccountCommand
import dev.alessiodam.kith.core.ExploreCommand
import dev.alessiodam.kith.core.IdentityCommand
import dev.alessiodam.kith.core.ProfileCommand
import dev.alessiodam.kith.core.SecurityCommand
import dev.alessiodam.kith.packs.PacksPage
import dev.alessiodam.kith.rooms.ownStatus
import dev.alessiodam.kith.rooms.presenceColor
import dev.alessiodam.kith.state.AppState
import dev.alessiodam.kith.state.Overlay
import dev.alessiodam.kith.theme.Icon
import dev.alessiodam.kith.theme.Icons
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Sizes
import dev.alessiodam.kith.ui.Avatar
import dev.alessiodam.kith.ui.Glyph
import dev.alessiodam.kith.ui.Header
import dev.alessiodam.kith.ui.ListRow
import dev.alessiodam.kith.ui.MenuRow
import dev.alessiodam.kith.ui.Panes
import dev.alessiodam.kith.ui.SectionLabel

enum class Section(val group: String, val label: String, val icon: Icon) {
    Accounts("Account", "Accounts", Icons.Members),
    Profile("Account", "Profile", Icons.Account),
    Account("Account", "Login and contact", Icons.Email),
    Privacy("Account", "Privacy", Icons.EyeOff),
    Encryption("Account", "Encryption", Icons.ShieldLock),
    Sessions("Account", "Sessions", Icons.Device),
    Identity("Account", "Being found", Icons.Search),
    BlockLists("Account", "Block lists", Icons.Ban),
    Homeserver("Account", "Homeserver", Icons.Compass),
    Appearance("App", "Appearance", Icons.Image),
    Customization("App", "Customization", Icons.Edit),
    Notifications("App", "Notifications", Icons.BellOutline),
    Voice("App", "Voice and video", Icons.Microphone),
    Gifs("App", "GIFs", Icons.Star),
    Emoji("App", "Emoji", Icons.Emoji),
    Advanced("App", "Advanced", Icons.Settings),
    Support("App", "Support Kith", Icons.Heart),
    About("App", "About", Icons.Source),
}

@Composable
fun SettingsScreen(state: AppState, opened: Section?, onBack: () -> Unit) {
    var section by rememberSaveable { mutableStateOf(opened) }
    var last by rememberSaveable { mutableStateOf(Section.Profile) }
    if (!state.settings.isAdmin) {
        section = section.takeIf { it != Section.Homeserver }
        last = last.takeIf { it != Section.Homeserver } ?: Section.Profile
    }
    section?.let { last = it }
    LaunchedEffect(Unit) {
        val client = state.client
        client.profile(ProfileCommand.LoadOwn)
        client.account(AccountCommand.Load)
        client.security(SecurityCommand.LoadDevices)
        client.identity(IdentityCommand.Load)
        client.explore(ExploreCommand.LoadIgnored)
        client.loadStorageProtection()
    }
    Panes(
        section != null,
        { section = null },
        below = { SectionList(state, onBack) { section = it } },
        empty = { SectionPage(state, last, { section = it }, onBack) },
    ) { SectionPage(state, last, { section = it }) { section = null } }
}

@Composable
private fun SectionPage(
    state: AppState,
    section: Section,
    open: (Section) -> Unit,
    back: () -> Unit,
) = when (section) {
    Section.Profile -> ProfilePage(state, back)
    Section.Accounts -> AccountsPage(state, back)
    Section.Account -> AccountPage(state, back)
    Section.Sessions -> SessionsPage(state, back)
    Section.Encryption -> EncryptionPage(state, back)
    Section.Identity -> IdentityPage(state, back)
    Section.BlockLists -> BlockListsPage(state, back)
    Section.Privacy -> PrivacyPage(state, back)
    Section.Appearance -> AppearancePage(state, back)
    Section.Customization -> CustomizationPage(state, back)
    Section.Voice -> VoicePage(state, back)
    Section.Notifications -> NotificationsPage(state, { open(Section.Account) }, back)
    Section.Emoji -> PacksPage(state, null, back)
    Section.Gifs -> GifsPage(state, back)
    Section.Homeserver -> HomeserverPage(state, back)
    Section.Advanced -> AdvancedPage(state, back)
    Section.Support -> SupportPage(state, back)
    Section.About -> AboutPage(state, back)
}

@Composable
private fun SectionList(state: AppState, onBack: () -> Unit, onOpen: (Section) -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .background(Palette.Surface),
    ) {
        Header("Settings", background = Palette.Surface, back = onBack)
        Column(
            Modifier
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(Sizes.Gap),
        ) {
            state.rooms.view.own?.let { own ->
                ListRow(
                    own.name,
                    detail = "${own.userId}\n${ownStatus(own)}",
                    onClick = { state.overlay = Overlay.Status },
                    leading = {
                        Avatar(
                            own.userId,
                            own.avatar,
                            Sizes.AvatarRail,
                            presence = presenceColor(own.presence),
                            around = Palette.Surface,
                        )
                    },
                ) { Glyph(Icons.Edit, label = "Set a status") }
            }
            val shown = Section.entries.filter { it != Section.Homeserver || state.settings.isAdmin }
            shown.groupBy { it.group }.forEach { (group, sections) ->
                SectionLabel(group)
                sections.forEach { section ->
                    MenuRow(section.icon, section.label, { onOpen(section) }, opens = true)
                }
            }
            Box(Modifier.padding(top = Sizes.Gap)) {
                val name = state.rooms.view.own?.name.orEmpty()
                MenuRow(Icons.LogOut, "Log out of $name", {
                    state.overlay = Overlay.Confirm(
                        "Log out of $name?",
                        "Log out",
                        "Set up recovery first if you have not, or you may lose access to your encrypted messages on this phone.",
                        danger = true,
                    ) { state.client.logout() }
                }, danger = true)
            }
        }
    }
}
