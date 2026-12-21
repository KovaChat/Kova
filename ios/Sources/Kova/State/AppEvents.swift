import KovaCore
import SwiftUI

private let loginIcon = 96

@MainActor
final class AppEvents {
    private unowned let state: AppState
    private let client: Client
    private var accounts: [AccountInfo] = []

    init(_ state: AppState) {
        self.state = state
        client = state.client
    }

    func handle(_ event: Event) {
        if timelineEvent(event) || accountsEvent(event) || loginEvent(event)
            || roomsEvent(event) || contentEvent(event) { return }
        if let roomId = event.roomId { state.chatOf(roomId)?.handle(event) }
    }

    private func timelineEvent(_ event: Event) -> Bool {
        switch event {
        case .timeline(let roomId, let changes):
            state.chatOf(roomId)?.main.timelineChanged(changes)
        case .unreadStart(let roomId, let readUntilMs, _):
            state.chatOf(roomId)?.main.readUntil(readUntilMs)
        case .thread(let value): state.chat?.threadEvent(value)
        default: return false
        }
        return true
    }

    private func accountsEvent(_ event: Event) -> Bool {
        let settings = state.settings
        switch event {
        case .accounts(let accounts, let active):
            self.accounts = accounts
            settings.accounts = accounts
            settings.active = active
        case .security(let value): settings.security(value)
        case .recovery(let value):
            settings.recovery = value
            state.recoveryChanged()
        case .recoveryKey(let value):
            settings.recoveryKey = value
            settings.makingKey = false
            client.security(command: .loadDevices)
        case .recovered(let problem):
            settings.recovered(problem)
            if problem == nil { client.security(command: .loadDevices) }
            if problem == nil, case .unlock = state.overlay?.kind { state.overlay = nil }
        case .storageProtection(let value): settings.protection = value
        case .admin(let value): settings.admin(value)
        case .identity(let value): settings.identity(value)
        case .emails(let value): settings.emails(value)
        case .bridges(let value): settings.bridges(value)
        case .policies(let value):
            settings.policies = value
            state.blocks.changed(value)
        case .qrLogin(let value):
            settings.qr = value
            if case .approve(let url) = value { openLogin(url) }
        case .account(let value): accountEvent(value)
        case .connection(let value): connectionChanged(value)
        default: return false
        }
        return true
    }

    private func loginEvent(_ event: Event) -> Bool {
        let login = state.screen.login
        switch event {
        case .loginRequired: if login?.ended?.again != false { showLogin() }
        case .loggedOut: showLogin()
        case .sessionEnded(let userId, let again): sessionEnded(userId, again)
        case .storageLocked(let wrong):
            var refusals = 0
            if case .unlock(let before) = state.screen { refusals = before }
            state.screen = .unlock(refusals: wrong ? refusals + 1 : refusals)
        case .loggedIn(let userId): loggedIn(userId)
        case .loginMethods(let value): login?.discovered(value)
        case .loginFailed(let value): login?.failed(value.message)
        case .passwordReset(let value):
            switch value {
            case .failed(let problem): login?.failed(problem.message)
            case .done: login?.passwordReset()
            }
        case .loginIcon(let key, let bytes):
            if let bytes, let icon = decodeSmall(bytes, size: loginIcon) { login?.icons[key] = icon.still }
        case .deviceLogin(let code, let url, let fullUrl):
            login?.showCode(DeviceCode(code: code, url: url, fullUrl: fullUrl))
        case .browserLogin(let url): openLogin(url)
        case .openLink(let url): state.openLink(url)
        case .auth(let value): state.auth = value
        default: return false
        }
        return true
    }

    private func contentEvent(_ event: Event) -> Bool {
        switch event {
        case .call(let value): state.call.update(value)
        case .callElsewhere(let value): state.call.elsewhere = value
        case .sounds(let value): state.call.sounds.handle(value)
        case .transfers(let value): state.transfers.load(value)
        case .transfer(let value): state.transferChanged(value)
        case .relay(let value): state.settings.relay = value
        case .working(let value): state.toasts.working = value
        case .avatarLoaded(let key, let size, let bytes): state.avatars.finished(key, size, bytes)
        case .mediaLoaded(let key, let thumbnail, let bytes):
            state.pictures.finished(key, thumbnail, bytes)
        case .emoji(let value):
            state.emoji.handle(value)
            state.packs.handle(value)
        case .gifs(let value):
            state.gifs.handle(value)
            if case .embed(let link, let embed) = value { state.previews.embedLoaded(link, embed) }
        case .mediaPreviews(let value): state.mediaPreviews = value
        case .serverFeatures(let value): state.features = value
        case .linkPreview(let link, let preview): state.previews.linkPreviewed(link, preview)
        case .message(let value): messageEvent(value)
        case .search(let id, let page): state.chat?.side?.search?.loaded(id, page)
        case .forwarded(let roomId):
            let name = state.rooms.room(roomId)?.name
            state.toasts.info(name.map { "Forwarded to \($0)." } ?? "Forwarded.")
        case .media(let value):
            state.files.handle(value)
            state.player.handle(value)
        case .failed(let value): state.failed(value)
        case .nicknames(let value): state.nicknamesChanged(value)
        case .ignoredUsers(let value): state.people.ignored = Set(value)
        case .room(let value): state.roomEvent(value)
        case .server(let value): serverEvent(event, value)
        default: return false
        }
        return true
    }

    private func messageEvent(_ event: MessageEvent) {
        switch event {
        case .edits(let id, let revisions): state.chat?.editsLoaded(id, revisions)
        case .editsFailed(let id): state.chat?.editsFailed(id)
        case .source(_, let json): state.source = json
        }
    }

    private func serverEvent(_ event: Event, _ value: ServerEvent) {
        state.chat?.handle(event)
        state.manage?.handle(value)
        switch value {
        case .done(let created):
            if let space = state.rooms.view.space { client.loadChannels(spaceId: space) }
            if let created { state.openWhenJoined(created) }
        case .failed(let problem): state.failed(problem)
        default: break
        }
    }

    private func roomsEvent(_ event: Event) -> Bool {
        let rooms = state.rooms
        switch event {
        case .roomsLoaded: rooms.loaded()
        case .rooms(let changes): roomsChanged(changes)
        case .spaces(let value): rooms.spacesChanged(value)
        case .channels(let spaceId, let channels): rooms.channelsChanged(spaceId, channels)
        case .notificationRules(let value):
            state.rules = value
            rooms.rulesChanged(value)
        case .people(let value): state.directory.known = value
        case .inbox(let id, let page): state.inbox.loaded(id, page)
        case .inboxChanged(let id, let changes): state.inbox.changed(id, changes)
        case .profile(let name, let avatar):
            rooms.update { view in
                if let name { view.own?.name = name }
                view.own?.avatar = avatar
            }
        case .profiles(let value): state.profileEvent(value)
        case .explore(let value):
            state.directory.handle(value)
            if case .spaceName(let spaceId, let name) = value { rooms.spaceNamed(spaceId, name) }
        case .joined(let roomId, let address):
            if let address, address == state.followed {
                state.followed = nil
                client.policy(command: .subscribe(value: roomId))
            } else {
                rooms.joinFinished(Set([roomId, address].compactMap(\.self)))
                state.openWhenJoined(roomId)
            }
        case .membershipFailed(let error, let address):
            state.pendingOpen = nil
            rooms.joinFinished(address.map { [$0] } ?? rooms.view.joining)
            state.failed(error)
        default: return false
        }
        return true
    }

    private func roomsChanged(_ changes: [RoomChange]) {
        state.rooms.roomsChanged(changes)
        if let open = state.manage, changes.contains(where: { $0.changed(open.id) }) {
            open.roomChanged()
        }
        if let open = state.chat, let room = state.rooms.room(open.room.id), room != open.room {
            open.room = room
        }
        if let pending = state.pendingOpen { state.openWhenJoined(pending) }
    }

    private func showLogin() {
        state.leave()
        state.screen = .login(LoginState(client))
    }

    private func sessionEnded(_ userId: String, _ again: Bool) {
        state.leave()
        let homeserver = accounts.first { $0.userId == userId }?.homeserver
        let ended = EndedSession(userId: userId, again: again)
        state.screen = .login(LoginState(client, ended: ended, homeserver: homeserver))
    }

    private func loggedIn(_ userId: String) {
        let isNew = state.screen.login?.page == .register
        state.leave(userId: userId)
        state.screen = .chats(userId: userId)
        if isNew, hasBridges(userId: userId) {
            state.settings.section = .bridges
            state.page = .settings
        }
        let own = OwnPerson(
            userId: userId, name: localPart(userId), avatar: nil, presence: .online, status: nil
        )
        state.rooms.update { $0.own = own }
        client.profile(command: .loadOwn)
        client.gifs(command: .loadLibrary)
        state.applyPrivacy()
        state.call.apply(state.preferences.now)
    }

    private func connectionChanged(_ connection: Connection) {
        if connection == .online {
            state.loadFailedPictures()
            if let chat = state.chat { client.loadMembers(roomId: chat.room.id) }
        }
        state.rooms.update { $0.connection = connection }
        if connection == .locked, !state.locked { client.account(command: .loadSupport) }
        state.locked = connection == .locked
    }

    private func accountEvent(_ event: AccountEvent) {
        switch event {
        case .support(let value): state.support = value
        case .details, .passwordChanged: state.settings.account(event)
        case .failed(let problem): if !state.locked { state.failed(problem) }
        }
    }

    private func openLogin(_ url: String) { state.openLogin(url) }
}

private extension RoomChange {
    func changed(_ id: String) -> Bool {
        if case .set(_, let room) = self { room.id == id } else { false }
    }
}

private extension Event {
    var roomId: String? {
        switch self {
        case .historyLoaded(let roomId, _), .draft(let roomId, _, _), .members(let roomId, _),
             .pins(let roomId, _, _), .pinnedTimeline(let roomId, _), .timelineFocus(let roomId, _),
             .newerLoaded(let roomId, _), .typing(let roomId, _), .excluded(let roomId, _): roomId
        default: nil
        }
    }
}
