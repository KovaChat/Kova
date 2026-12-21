package dev.alessiodam.kova.state

import dev.alessiodam.kova.chat.localPart
import dev.alessiodam.kova.core.AccountCommand
import dev.alessiodam.kova.core.AccountEvent
import dev.alessiodam.kova.core.AccountInfo
import dev.alessiodam.kova.core.Connection
import dev.alessiodam.kova.core.DoneAnswer
import dev.alessiodam.kova.core.Emoji
import dev.alessiodam.kova.core.Event
import dev.alessiodam.kova.core.ExploreEvent
import dev.alessiodam.kova.core.GifCommand
import dev.alessiodam.kova.core.GifEvent
import dev.alessiodam.kova.core.MessageEvent
import dev.alessiodam.kova.core.PolicyCommand
import dev.alessiodam.kova.core.Presence
import dev.alessiodam.kova.core.ProfileCommand
import dev.alessiodam.kova.core.QrLoginEvent
import dev.alessiodam.kova.core.RoomChange
import dev.alessiodam.kova.core.SecurityCommand
import dev.alessiodam.kova.core.ServerEvent
import dev.alessiodam.kova.core.hasBridges
import dev.alessiodam.kova.login.DeviceCode
import dev.alessiodam.kova.login.EndedSession
import dev.alessiodam.kova.login.LoginPage
import dev.alessiodam.kova.login.LoginState
import dev.alessiodam.kova.rooms.OwnPerson
import dev.alessiodam.kova.security.promptEncryption
import dev.alessiodam.kova.settings.Section

private const val LOGIN_ICON = 96

class AppEvents(private val state: AppState) {
    private val client = state.client
    private var accounts = emptyList<AccountInfo>()

    fun inOrder(event: Event): Boolean {
        when (event) {
            is Event.TimelineFocus -> state.chatOf(event.roomId)?.main?.focused(event.eventId)
            is Event.Timeline -> state.chatOf(event.roomId)?.main?.timelineChanged(event.changes)
            is Event.UnreadStart -> state.chatOf(event.roomId)?.main?.readUntil(event.readUntilMs)
            is Event.Thread -> state.chat?.threadEvent(event.value)
            else -> return false
        }
        return true
    }

    fun handle(event: Event) {
        when (event) {
            is Event.Accounts -> {
                accounts = event.accounts
                state.settings.accounts = event.accounts
                state.settings.active = event.active
            }
            is Event.Call -> state.call.update(event.value)
            is Event.CallElsewhere -> state.call.elsewhere = event.value
            is Event.Sounds -> state.call.sounds.handle(event.value)
            is Event.Working -> state.working = event.value
            is Event.Relay -> state.settings.hasRelay = event.value
            is Event.Transfers -> state.transfers.remembered(event.value)
            is Event.Transfer -> state.transfers.changed(event.value)
            is Event.Security -> state.settings.security(event.value)
            is Event.Recovery -> {
                state.settings.recovery = event.value
                if (state.settings.encryptionOpen) {
                    client.security(SecurityCommand.LoadDevices)
                }
                state.rooms.update { it.copy(recovery = event.value) }
                state.promptEncryption()
            }
            is Event.RecoveryKey -> {
                state.settings.keyArrived(event.value)
                client.security(SecurityCommand.LoadDevices)
            }
            is Event.Recovered -> {
                state.settings.recovered(event.value)
                if (event.value == null) {
                    client.security(SecurityCommand.LoadDevices)
                }
            }
            is Event.StorageProtection -> state.settings.protection = event.value
            is Event.Admin -> state.settings.admin(event.value)
            is Event.Identity -> state.settings.identity(event.value)
            is Event.Policies -> {
                state.settings.policies = event.value
                state.blocks.changed(event.value)
            }
            is Event.QrLogin -> {
                state.settings.qr = event.value
                (event.value as? QrLoginEvent.Approve)?.let { state.openLogin(it.value) }
            }
            Event.LoginRequired -> if (!showsEndedNotice()) showLogin()
            Event.LoggedOut -> {
                state.push.stop()
                state.transfers.forgetFiles()
                showLogin()
            }
            is Event.SessionEnded -> sessionEnded(event)
            is Event.StorageLocked -> {
                val refusals = (state.screen as? Screen.Unlock)?.refusals ?: 0
                state.screen = Screen.Unlock(if (event.wrongPassword) refusals + 1 else refusals)
            }
            is Event.LoggedIn -> {
                val isNew = login()?.page == LoginPage.Register
                state.leave(event.userId)
                state.screen = Screen.Chats(event.userId)
                if (isNew && hasBridges(event.userId)) {
                    state.page = Page.Settings(Section.Bridges)
                }
                val local = localPart(event.userId)
                val own = OwnPerson(event.userId, local, null, Presence.ONLINE, null)
                state.rooms.update { it.copy(own = own) }
                client.profile(ProfileCommand.LoadOwn)
                client.gifs(GifCommand.LoadLibrary)
                state.applyPrivacy()
                state.followPush()
                state.call.apply(state.preferences.now)
            }
            is Event.LoginMethods -> login()?.discovered(event.value)
            is Event.LoginFailed -> login()?.failed(event.value.message)
            is Event.PasswordReset -> when (val answer = event.value) {
                is DoneAnswer.Failed -> login()?.failed(answer.problem.message)
                else -> login()?.passwordReset()
            }
            is Event.LoginIcon -> event.bytes?.let { bytes ->
                decodeSmall(bytes, LOGIN_ICON)?.let { login()?.icons?.put(event.key, it) }
            }
            is Event.DeviceLogin ->
                login()?.showCode(DeviceCode(event.code, event.url, event.fullUrl))
            is Event.BrowserLogin -> state.openLogin(event.value)
            is Event.OpenLink -> state.openLink(event.value)
            is Event.Auth -> state.auth = event.value
            is Event.Connection -> connectionChanged(event.value)
            is Event.Account -> accountEvent(event.value)
            is Event.AvatarLoaded -> state.avatars.finished(event.key, event.size, event.bytes)
            is Event.MediaLoaded -> state.pictures.finished(event.key, event.thumbnail, event.bytes)
            is Event.Emoji -> {
                state.emoji.handle(event.value)
                state.packs.handle(event.value)
            }
            is Event.Gifs -> {
                state.gifs.handle(event.value)
                (event.value as? GifEvent.Embed)?.let { state.previews.embedLoaded(it.link, it.embed) }
            }
            is Event.LinkPreview -> state.previews.linkPreviewed(event.link, event.preview)
            is Event.Message -> when (val answer = event.value) {
                is MessageEvent.Edits -> state.edits = answer.revisions
                is MessageEvent.EditsFailed ->
                    if (state.overlay is Overlay.Edits) state.overlay = null
                is MessageEvent.Source -> state.source = answer.json
            }
            is Event.Search ->
                (state.chat?.side as? Side.Search)?.model?.loaded(event.id, event.page)
            is Event.Forwarded -> {
                val name = state.rooms.room(event.roomId)?.name
                state.toasts.info(if (name == null) "Forwarded." else "Forwarded to $name.")
            }
            is Event.Media -> state.files.handle(event.value)
            is Event.Failed -> state.failed(event.value)
            is Event.Nicknames -> state.nicknamesChanged(event.value)
            is Event.IgnoredUsers -> state.people.ignored = event.value.toSet()
            is Event.Room -> state.roomEvent(event.value)
            is Event.Server -> {
                state.chat?.handle(event)
                state.manage?.handle(event.value)
                if (event.value is ServerEvent.Done) {
                    state.rooms.view.space?.let(client::loadChannels)
                }
                when (val answer = event.value) {
                    is ServerEvent.Failed -> state.failed(answer.value)
                    is ServerEvent.Done -> answer.created?.let(state::openWhenJoined)
                    else -> Unit
                }
            }
            else -> if (!roomsEvent(event)) event.roomId()?.let(state::chatOf)?.handle(event)
        }
    }

    private fun roomsEvent(event: Event): Boolean {
        when (event) {
            Event.RoomsLoaded -> state.rooms.loaded()
            is Event.Rooms -> {
                state.rooms.roomsChanged(event.value)
                state.manage?.let { open ->
                    if (event.value.any { (it as? RoomChange.Set)?.value?.id == open.id }) {
                        open.roomChanged(state.rooms.room(open.id)?.rights)
                    }
                }
                state.chat?.let { open ->
                    state.rooms.room(open.room.id)?.let { open.room = it }
                }
                state.pendingOpen?.let(state::openWhenJoined)
            }
            is Event.Spaces -> state.rooms.spacesChanged(event.value)
            is Event.Channels -> state.rooms.channelsChanged(event.spaceId, event.channels)
            is Event.NotificationRules -> {
                state.rules = event.value
                state.rooms.rulesChanged(event.value)
            }
            is Event.ServerFeatures -> state.features = event.value
            is Event.Emails -> state.settings.emails(event.value)
            is Event.Bridges -> state.settings.bridges.handle(event.value)
            is Event.MediaPreviews -> state.mediaPreviews = event.value
            is Event.People -> state.directory.known = event.value
            is Event.Inbox -> state.inbox.loaded(event.id, event.page)
            is Event.InboxChanged -> state.inbox.changed(event.id, event.changes)
            is Event.Profile -> state.rooms.update { view ->
                view.copy(
                    own = view.own?.copy(
                        name = event.name ?: view.own.name,
                        avatar = event.avatar,
                    ),
                )
            }
            is Event.Profiles -> state.profileEvent(event.value)
            is Event.Explore -> {
                state.directory.handle(event.value)
                (event.value as? ExploreEvent.SpaceName)
                    ?.let { state.rooms.spaceNamed(it.spaceId, it.name) }
            }
            is Event.Joined -> if (event.address != null && event.address == state.followed) {
                state.followed = null
                client.policy(PolicyCommand.Subscribe(event.roomId))
            } else {
                state.rooms.joinFinished(setOfNotNull(event.roomId, event.address))
                state.openWhenJoined(event.roomId)
            }
            is Event.MembershipFailed -> {
                state.pendingOpen = null
                state.rooms.joinFinished(event.address?.let(::setOf) ?: state.rooms.view.joining)
                state.failed(event.error)
            }
            else -> return false
        }
        return true
    }

    private fun login() = (state.screen as? Screen.Login)?.state

    private fun showsEndedNotice() = login()?.let { it.ended?.again == false } == true

    private fun showLogin() {
        state.leave()
        state.screen = Screen.Login(LoginState(client))
    }

    private fun sessionEnded(event: Event.SessionEnded) {
        state.push.stop()
        state.leave()
        val homeserver = accounts.firstOrNull { it.userId == event.userId }?.homeserver
        val ended = EndedSession(event.userId, event.canLogInAgain)
        state.screen = Screen.Login(LoginState(client, ended, homeserver))
    }

    private fun connectionChanged(connection: Connection) {
        val online = connection == Connection.ONLINE
        if (online) {
            state.loadPicturesAgain()
        }
        if (online && state.rooms.view.connection != Connection.ONLINE) {
            state.chat?.let { client.loadMembers(it.room.id) }
        }
        state.rooms.update { it.copy(connection = connection) }
        if (connection == Connection.LOCKED && !state.locked) {
            client.account(AccountCommand.LoadSupport)
        }
        state.locked = connection == Connection.LOCKED
    }

    private fun accountEvent(event: AccountEvent) {
        when (event) {
            is AccountEvent.Support -> state.support = event.value
            is AccountEvent.Details, AccountEvent.PasswordChanged -> state.settings.account(event)
            is AccountEvent.Failed -> if (!state.locked) state.failed(event.value)
        }
    }

}

private fun Event.roomId(): String? = when (this) {
    is Event.HistoryLoaded -> roomId
    is Event.Draft -> roomId
    is Event.Members -> roomId
    is Event.Pins -> roomId
    is Event.PinnedTimeline -> roomId
    is Event.NewerLoaded -> roomId
    is Event.Typing -> roomId
    is Event.Excluded -> roomId
    else -> null
}
