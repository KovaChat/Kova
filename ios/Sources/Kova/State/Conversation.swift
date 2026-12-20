import KovaCore
import SwiftUI

@MainActor @Observable
final class Conversation: Identifiable {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let roomId: String
    let rootId: String?
    let composer: ComposerModel
    private(set) var rows: [ChatRow] = []
    private(set) var folded: [ChatRow] = []
    private(set) var loaded = false
    private(set) var reachedStart = false
    private(set) var pagesLoaded = 0
    private(set) var expandedRuns: Set<String> = []
    private(set) var opened: [String: Opened] = [:]
    private(set) var focus: String?
    private(set) var target: String?
    @ObservationIgnored private(set) var cameFrom: UInt64?
    @ObservationIgnored private var reachedEnd = false
    @ObservationIgnored private var loadingNewer = false
    @ObservationIgnored private let builder: RowBuilder
    @ObservationIgnored private var items: FollowedList<ChatRow?>
    @ObservationIgnored private var readUntilMs: UInt64?
    @ObservationIgnored private var loadingOlder = false
    @ObservationIgnored private var seeking = false

    init(
        _ client: Client,
        roomId: String,
        rootId: String?,
        composer: ComposerModel,
        builder: RowBuilder
    ) {
        self.client = client
        self.roomId = roomId
        self.rootId = rootId
        self.composer = composer
        self.builder = builder
        items = FollowedList { client.listBroken(list: rootId == nil ? .messages : .thread) }
    }

    func timelineChanged(_ changes: [TimelineChange]) {
        guard items.apply(changes.map { ListChange($0, builder.build) }) else { return }
        publish()
        loaded = true
    }

    func readUntil(_ timestampMs: UInt64) {
        readUntilMs = timestampMs
        publish()
    }

    func historyLoaded(_ start: Bool) {
        loadingOlder = false
        reachedStart = start
        loaded = true
        pagesLoaded += 1
        if seeking { jumpToUnread() }
    }

    func loadOlder() {
        guard !loadingOlder, !reachedStart else { return }
        loadingOlder = true
        if rootId == nil { client.loadOlder() } else { client.thread(command: .loadOlder) }
    }

    func jumpTo(_ eventId: String) {
        target = eventId
        cameFrom = nil
        if message(eventId) == nil, rootId == nil {
            restart(eventId)
            client.openAt(roomId: roomId, eventId: eventId)
        }
    }

    func jumpToUnread() {
        guard let first = rows.lazy.compactMap(\.text).first else { return }
        seeking = first.unreadStart && !reachedStart
        if seeking {
            loadOlder()
        } else {
            target = rows.lazy.compactMap(\.text).first { $0.unreadStart }?.message.id.value
        }
    }

    func landed() { target = nil }

    func arrived() { cameFrom = nil }

    func focused(_ eventId: String?) {
        guard eventId != focus else { return }
        restart(eventId)
        // The room may have shown the message before its surroundings came, and the jump was over then.
        if let eventId { target = eventId }
    }

    func toNewest() {
        if focus != nil {
            restart(nil)
            client.openRoom(roomId: roomId)
        }
    }

    func loadNewer() {
        guard focus != nil, !loadingNewer, !reachedEnd, !rows.isEmpty else { return }
        loadingNewer = true
        client.loadNewer()
    }

    func newerLoaded(_ end: Bool) {
        loadingNewer = false
        reachedEnd = end
        pagesLoaded += 1
    }

    func toggleRun(_ head: String) { expandedRuns.formSymmetricDifference([head]) }

    func reveal(_ key: String, _ secret: Int) { opened[key, default: Opened()].secrets.insert(secret) }

    func toggleCode(_ key: String, _ block: Int) {
        opened[key, default: Opened()].blocks.formSymmetricDifference([block])
    }

    func message(_ id: String) -> TextRow? {
        rows.lazy.compactMap(\.text).first { $0.message.id.value == id }
    }

    private func restart(_ eventId: String?) {
        focus = eventId
        cameFrom = rows.first?.timestampMs
        items.restart()
        rows = []
        folded = []
        loaded = false
        reachedStart = false
        reachedEnd = false
        loadingOlder = false
        loadingNewer = false
        seeking = false
    }

    private func publish() {
        rows = arrange(items.items, readUntilMs: readUntilMs)
        folded = foldAlbums(rows)
    }
}
