import KovaCore
import SwiftUI

enum Screen {
    case starting
    case login(LoginState)
    case unlock(refusals: Int)
    case chats(userId: String)

    var login: LoginState? {
        if case .login(let state) = self { state } else { nil }
    }

    var userId: String? {
        if case .chats(let userId) = self { userId } else { nil }
    }
}

private let noFeatures = ServerFeatures(jumpToDate: false, loginCodes: false, policyServers: false)
private let syncTime = Duration.milliseconds(1500)

@MainActor @Observable
final class AppState {
    @ObservationIgnored let client: Client
    let toasts = Toasts()
    let preferences = Preferences()
    let directory: Directory
    let inbox: InboxModel
    let call: CallModel
    let blocks = Blocks()
    let packs: PacksModel
    let files: MediaFiles
    let transfers: TransfersModel
    let player = ClipPlayer()
    @ObservationIgnored let avatars: Avatars
    @ObservationIgnored let pictures: Pictures
    let emoji: EmojiModel
    let gifs: GifModel
    @ObservationIgnored private(set) var previews: PreviewsModel!
    @ObservationIgnored private(set) var events: AppEvents!
    var screen = Screen.starting
    var auth: AuthPrompt?
    var support: ServerSupport?
    var locked = false
    var card: PreviewAnswer?
    var page: Page?
    var rules: NotificationRules?
    var mediaPreviews = standardPreviews
    var features = noFeatures
    var advanced: Advanced?
    var settings: SettingsModel
    private(set) var manage: ManageModel?
    var overlay: Overlay?
    var people: PeopleModel
    var rooms: RoomsModel
    var chat: ChatModel?
    var source: String?
    @ObservationIgnored var device: DeviceEvents?
    @ObservationIgnored var followed: String?
    @ObservationIgnored var pendingOpen: String?
    @ObservationIgnored var encryptionPrompted = false
    private var before: Screen?
    @ObservationIgnored private var reports: ProblemReports?

    init(_ client: Client) {
        self.client = client
        let nobody = PeopleModel(client, userId: "")
        people = nobody
        rooms = RoomsModel(client, nobody, preferences)
        directory = Directory(client)
        inbox = InboxModel(client)
        call = CallModel(client)
        packs = PacksModel(client, toasts)
        files = MediaFiles(client, toasts)
        transfers = TransfersModel(client, toasts)
        avatars = Avatars(avatars: { client.loadAvatar(media: $0, size: $1) })
        pictures = Pictures { client.loadMedia(media: $0, thumbnail: $1) }
        emoji = EmojiModel(client)
        gifs = GifModel(client, toasts)
        settings = SettingsModel(client, toasts)
        settings.failed = { [weak self] in self?.failed($0) }
        previews = PreviewsModel(client, preferences) { [weak self] in
            self?.chat?.room.encrypted == true
        }
        let sounds = MuteSoundPlayer()
        call.onChoice = { [preferences] in if preferences.now.muteSounds { sounds.play($0) } }
        events = AppEvents(self)
    }

    var clock: Clock { Clock(zone: .autoupdatingCurrent, clock24h: preferences.now.clock24h) }

    var canGoBack: Bool { before != nil }

    func show(_ kind: Overlay.Kind) { overlay = Overlay(kind: kind) }

    func copy(_ text: String) { UIPasteboard.general.string = text }

    func manage(_ id: String) -> ManageModel {
        if let manage, manage.id == id { return manage }
        let space = rooms.spaces.contains { $0.id == id } || rooms.room(id)?.isSpace == true
        let model = ManageModel(
            client,
            id: id,
            space: space,
            spaceId: space ? nil : rooms.view.space,
            later: { act in
                Task {
                    try? await Task.sleep(for: syncTime)
                    act()
                }
            }
        )
        manage = model
        return model
    }

    func placeName(_ id: String) -> String {
        rooms.room(id)?.name
            ?? rooms.spaces.first { $0.id == id }?.name
            ?? rooms.view.space.flatMap { space in
                rooms.channelsOf(space).first { $0.id == id }?.name
            }
            ?? id
    }

    func change(_ update: (inout Choices) -> Void) {
        let showedRoomChanges = preferences.now.showRoomChanges
        preferences.change(update)
        applyPrivacy()
        rooms.refresh()
        if preferences.now.showRoomChanges != showedRoomChanges { reopenRoom() }
    }

    func mayNotify(_ event: Event) -> Bool {
        guard case .notification(_, _, let senderId, _, _, _, _, _, _, _) = event else { return true }
        return preferences.now.notifications && blocks.person(senderId) == nil
    }

    func answerReports(_ share: Bool) {
        change {
            $0.sharesReports = share
            $0.reportsSince = share ? .now : nil
        }
        startReports()
    }

    func startReports() {
        reports?.stop()
        reports = ProblemReports.start(client, since: preferences.now.reportsSince)
    }

    func applyPrivacy() {
        client.setShowsRoomChanges(shows: preferences.now.showRoomChanges)
        client.setPrivacy(
            readReceipts: preferences.now.readReceipts,
            typing: preferences.now.typingNotices
        )
        client.setHidesAddress(
            inCalls: preferences.now.hidesAddressInCalls, inFiles: preferences.now.hidesAddress
        )
    }

    func keepScreenOn() {
        UIApplication.shared.isIdleTimerDisabled = call.state != nil || transfers.running
    }

    func addAccount() {
        before = screen
        page = nil
        screen = .login(LoginState(client))
    }

    func goBack() {
        guard let before else { return }
        client.cancelLogin()
        screen = before
        self.before = nil
    }

    func switchAccount(_ id: String) {
        page = nil
        if chat != nil { closeRoom() }
        client.switchAccount(id: id)
    }

    func openSettings(_ section: SettingsSection? = nil) {
        settings.section = section
        page = .settings
    }

    func clearCache() {
        player.stop()
        files.close()
        Task {
            await Task.detached {
                let manager = FileManager.default
                guard let folder = manager.urls(for: .cachesDirectory, in: .userDomainMask).first else {
                    return
                }
                let found = try? manager.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
                for file in found ?? [] { try? manager.removeItem(at: file) }
            }.value
            toasts.info("Deleted.")
        }
    }

    func openProfile(_ userId: String, _ name: String, _ avatar: MediaRef?) {
        people.openCard(userId, roomId: chat?.room.id, spaceId: rooms.view.space)
        show(.profile(userId: userId, name: name, avatar: avatar))
    }

    func answerAuth(_ answer: AuthAnswer) {
        if let auth { client.answerAuth(id: auth.id, answer: answer) }
        auth = nil
    }

    func loadFailedPictures() {
        avatars.forgetFailed()
        emoji.images.forgetFailed()
        gifs.previews.forgetFailed()
        pictures.forgetFailed()
    }

    func pause() {
        chat?.storeDrafts()
        chat?.setActive(false)
        inbox.pause()
        settings.loginCode = nil
        call.appShown(false)
        client.profile(command: .pausePresence(value: true))
    }

    func resume() {
        loadFailedPictures()
        chat?.setActive(true)
        inbox.resume()
        call.appShown(true)
        client.profile(command: .pausePresence(value: false))
    }

    func chatOf(_ roomId: String) -> ChatModel? { chat?.room.id == roomId ? chat : nil }

    func leave(userId: String = "") {
        player.stop()
        chat?.discardVoice()
        files.forget()
        chat = nil
        auth = nil
        locked = false
        pendingOpen = nil
        overlay = nil
        page = nil
        manage = nil
        rules = nil
        mediaPreviews = standardPreviews
        features = noFeatures
        transfers.reset()
        call.elsewhere = nil
        keepScreenOn()
        before = nil
        let fresh = SettingsModel(client, toasts)
        fresh.failed = settings.failed
        fresh.accounts = settings.accounts
        fresh.active = settings.active
        settings = fresh
        rooms.close()
        people = PeopleModel(client, userId: userId)
        rooms = RoomsModel(client, people, preferences)
    }

    func failed(_ problem: Problem) {
        let offline = rooms.view.connection != .online
        if !problem.cancelled && !(offline && problem.offline) { toasts.error(problem.message) }
    }
}
