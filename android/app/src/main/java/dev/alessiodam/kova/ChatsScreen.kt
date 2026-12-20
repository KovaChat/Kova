package dev.alessiodam.kova

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.statusBars
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.ChatScreen
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.login.AskForNetwork
import dev.alessiodam.kova.login.AuthPage
import dev.alessiodam.kova.login.PageIntro
import dev.alessiodam.kova.manage.InvitePage
import dev.alessiodam.kova.manage.ManageScreen
import dev.alessiodam.kova.pages.ExplorePage
import dev.alessiodam.kova.pages.FindPage
import dev.alessiodam.kova.pages.InboxPage
import dev.alessiodam.kova.pages.InvitesPage
import dev.alessiodam.kova.rooms.RoomsActions
import dev.alessiodam.kova.rooms.RoomsScreen
import dev.alessiodam.kova.rooms.SidebarRow
import dev.alessiodam.kova.security.EncryptionBanner
import dev.alessiodam.kova.security.openEncryption
import dev.alessiodam.kova.settings.SettingsScreen
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.state.closeRoom
import dev.alessiodam.kova.state.devicesOpen
import dev.alessiodam.kova.state.open
import dev.alessiodam.kova.state.openLink
import dev.alessiodam.kova.transfers.DevicesScreen
import dev.alessiodam.kova.ui.Panes
import dev.alessiodam.kova.ui.SlidingPane

private const val RELEASES = "https://github.com/KovaChat/Kova/releases/latest"

@Composable
fun ChatsScreen(state: AppState) {
    val close = {
        state.page = when (val page = state.page) {
            is Page.RoomSettings -> page.back
            is Page.Invite -> page.back
            else -> null
        }
    }
    var lastPage by remember(state) { mutableStateOf(state.page) }
    state.page?.let { lastPage = it }
    SlidingPane(state.page != null, close, below = { Chats(state) }) {
        when (val page = lastPage) {
            Page.Find -> FindPage(state, close)
            Page.Explore -> ExplorePage(state, close)
            Page.Inbox -> InboxPage(state, close)
            is Page.Settings -> SettingsScreen(state, page.section, close)
            Page.Invites -> InvitesPage(state, close)
            is Page.RoomSettings -> {
                val model = remember(page.id) { state.manage(page.id) }
                ManageScreen(state, model) { state.page = page.back }
            }
            is Page.Invite -> {
                val model = remember(page.id) { state.manage(page.id) }
                InvitePage(state, model) { state.page = page.back }
            }
            null -> Unit
        }
    }
}

@Composable
private fun Chats(state: AppState) {
    val actions = remember(state) {
        RoomsActions(
            select = { state.rooms.select(it) },
            open = state::open,
            roomMenu = { state.overlay = Overlay.Room(it) },
            callerMenu = {
                if (it.userId != state.people.userId) {
                    state.overlay = Overlay.Sound(it.userId, it.name)
                }
            },
            spaceMenu = {
                state.rooms.view.space?.let { state.overlay = Overlay.Space(it) }
            },
            categoryMenu = { state.overlay = Overlay.Category(it) },
            addSpace = { state.overlay = Overlay.AddMenu },
            switcher = { state.page = Page.Find },
            newMessage = { state.page = Page.Find },
            profile = {
                state.rooms.view.own?.let { state.openProfile(it.userId, it.name, it.avatar) }
            },
            settings = { state.page = Page.Settings() },
            download = { state.openLink(RELEASES) },
            dismissVersion = state.newVersion::dismiss,
        )
    }
    Column(Modifier.fillMaxSize()) {
        EncryptionBanner(state.rooms.view.recovery, state::openEncryption)
        Box(Modifier.consumeWindowInsets(WindowInsets.statusBars)) { ChatPanes(state, actions) }
    }
}

@Composable
private fun ChatPanes(state: AppState, actions: RoomsActions) {
    val chat = state.chat
    var lastChat by remember { mutableStateOf(chat) }
    if ((chat != null || state.devicesOpen) && chat !== lastChat) {
        lastChat = chat
    }
    Panes(
        open = chat != null || state.devicesOpen,
        onClose = state::closeRoom,
        below = {
            RoomsScreen(state.rooms.view, state.newVersion.offered, actions) {
                AskToNotify(state)
                AskForNetwork(state)
            }
        },
        empty = {
            AuthPage { NoRoomOpen(state) }
        },
        above = {
            when (val shown = lastChat) {
                null -> DevicesScreen(state)
                else -> ChatScreen(state, shown)
            }
        },
    )
}

@Composable
private fun NoRoomOpen(state: AppState) {
    val view = state.rooms.view
    val space = view.space
    val hint = when {
        view.navigation.sidebar.any { it !is SidebarRow.MyDevices && it !is SidebarRow.Inbox } ->
            "Pick a room on the left, or start something new."
        space == null -> "You are not in any rooms yet. Join one, message someone, or create a room or space."
        state.rooms.rights(space).allows(RoomRights::manageRooms) ->
            "This space has no rooms yet. Create one to get started."
        else -> "This space has no rooms yet."
    }
    PageIntro(if (space == null) "Welcome to Kova" else view.title, hint)
}
