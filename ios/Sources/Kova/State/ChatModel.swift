import KovaCore
import SwiftUI

enum Side {
    case members
    case threads
    case pins
    case search(SearchModel)
    case thread(Conversation, fromList: Bool)

    var conversation: Conversation? {
        if case .thread(let conversation, _) = self { conversation } else { nil }
    }

    var search: SearchModel? {
        if case .search(let model) = self { model } else { nil }
    }

    func isSame(as other: Side?) -> Bool {
        switch (self, other) {
        case (.members, .members), (.threads, .threads), (.pins, .pins): true
        case (.search(let one), .search(let two)): one === two
        case (.thread(let one, _), .thread(let two, _)): one === two
        default: false
        }
    }
}

@MainActor @Observable
final class ChatModel {
    @ObservationIgnored let client: Client
    @ObservationIgnored private let makeComposer: (_ roomId: String, _ rootId: String?) -> ComposerModel
    @ObservationIgnored let builder: RowBuilder
    var room: RoomSummary
    var histories: [String: EditHistory] = [:]
    let main: Conversation
    let members: MembersModel
    private(set) var pins: Set<String> = []
    private(set) var canPin = false
    private(set) var typing: [NamePair] = []
    private(set) var excluded: [NamePair] = []
    private(set) var side: Side?
    private(set) var pinned: [TextRow] = []
    private(set) var threads: [ThreadEntry]?
    private(set) var moreThreads = false
    @ObservationIgnored private var pinnedItems: FollowedList<ChatRow?>
    @ObservationIgnored private var reading = Reading.newest
    @ObservationIgnored private var active = true
    @ObservationIgnored private var until: MessageId?

    init(
        _ client: Client,
        _ room: RoomSummary,
        composer: @escaping (_ roomId: String, _ rootId: String?) -> ComposerModel,
        builder: RowBuilder
    ) {
        self.client = client
        self.room = room
        pinnedItems = FollowedList { client.listBroken(list: .pins) }
        self.builder = builder
        makeComposer = composer
        main = Conversation(
            client,
            roomId: room.id,
            rootId: nil,
            composer: composer(room.id, nil),
            builder: builder
        )
        members = MembersModel(client, roomId: room.id)
    }

    func handle(_ event: Event) {
        switch event {
        case .historyLoaded(_, let start): main.historyLoaded(start)
        case .draft(_, let threadId, let draft):
            let place = threadId == nil ? main : side?.conversation
            if place?.rootId == threadId { place?.composer.draftLoaded(draft) }
        case .members(_, let listing): members.loaded(listing)
        case .server(let value): members.handle(value)
        case .typing(_, let users): typing = users
        case .excluded(_, let users): excluded = users
        case .timelineFocus(_, let eventId): main.focused(eventId)
        case .newerLoaded(_, let end): main.newerLoaded(end)
        case .pinnedTimeline(_, let changes):
            guard pinnedItems.apply(changes.map { ListChange($0, builder.build) }) else { return }
            pinned = pinnedItems.items.compactMap { $0?.text }.reversed()
        case .pins(_, let eventIds, let canPin):
            pins = Set(eventIds)
            self.canPin = canPin
        default: break
        }
    }

    func threadEvent(_ event: ThreadEvent) {
        let thread = side?.conversation
        switch event {
        case .timeline(let rootId, let changes):
            if thread?.rootId == rootId { thread?.timelineChanged(changes) }
        case .historyLoaded(let rootId, let start):
            if thread?.rootId == rootId { thread?.historyLoaded(start) }
        case .listed(let roomId, let found, let more):
            if roomId == room.id {
                threads = found
                moreThreads = more
            }
        }
    }

    func show(_ next: Side?) {
        if next == nil && side == nil || next?.isSame(as: side) == true { return }
        leave(side)
        side = next
        switch next {
        case .threads: client.thread(command: .showList(value: true))
        case .pins: client.showPins(show: true)
        default: break
        }
    }

    func openThread(_ rootId: String) {
        let fromList = Side.threads.isSame(as: side)
        leave(side)
        let conversation = Conversation(
            client,
            roomId: room.id,
            rootId: rootId,
            composer: makeComposer(room.id, rootId),
            builder: builder
        )
        side = .thread(conversation, fromList: fromList)
        client.thread(command: .open(value: rootId))
    }

    func closeSide() {
        if case .thread(_, fromList: true) = side { show(.threads) } else { show(nil) }
    }

    func setActive(_ shown: Bool) {
        active = shown
        sendReading()
    }

    func scrolledTo(_ message: MessageId?) {
        until = message
        sendReading()
    }

    func storeDrafts() {
        main.composer.storeDraft()
        side?.conversation?.composer.storeDraft()
    }

    func discardVoice() {
        main.composer.discardVoice()
        side?.conversation?.composer.discardVoice()
    }

    private func sendReading() {
        let next: Reading = !active ? .paused : until.map { .until(value: $0) } ?? .newest
        if next != reading {
            reading = next
            client.setReading(reading: next)
        }
    }

    private func leave(_ left: Side?) {
        switch left {
        case .thread(let conversation, _):
            conversation.composer.storeDraft()
            conversation.composer.discardVoice()
            client.thread(command: .close)
        case .threads: client.thread(command: .showList(value: false))
        case .pins:
            client.showPins(show: false)
            pinnedItems.restart()
            pinned = []
        default: break
        }
    }
}
