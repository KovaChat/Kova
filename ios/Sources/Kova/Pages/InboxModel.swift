import KovaCore
import SwiftUI

@MainActor @Observable
final class InboxModel {
    @ObservationIgnored private let client: Client
    private(set) var mentionsOnly = true
    private(set) var entries: [InboxEntry] = []
    private(set) var loading = false
    private(set) var problem: String?
    private(set) var next: String?
    @ObservationIgnored private var id: UInt64 = 0
    @ObservationIgnored private var shown = false
    @ObservationIgnored private var replaces = false

    init(_ client: Client) { self.client = client }

    func open(mentions: Bool? = nil) {
        mentionsOnly = mentions ?? mentionsOnly
        entries = []
        shown = true
        start()
    }

    func close() {
        guard shown else { return }
        shown = false
        entries = []
        stop()
    }

    func pause() { if shown { stop() } }

    // The entries stay until the first page is back, so the position is kept.
    func resume() { if shown { start() } }

    func loadMore() { if next != nil, !loading, problem == nil { load() } }

    func load() {
        loading = true
        problem = nil
        client.loadInbox(request: InboxRequest(id: id, mentionsOnly: mentionsOnly, from: next))
    }

    func loaded(_ id: UInt64, _ answer: InboxAnswer) {
        guard id == self.id else { return }
        switch answer {
        case .loaded(let page): show(page)
        case .failed(let failure):
            loading = false
            problem = failure.message
        }
    }

    func changed(_ id: UInt64, _ changes: [InboxChange]) {
        guard id == self.id else { return }
        for change in changes {
            if case .reset(let page) = change {
                replaces = true
                show(page)
            } else {
                entries = entries.with(change)
            }
        }
    }

    func markRead(_ rooms: Set<String>) {
        for index in entries.indices where rooms.contains(entries[index].roomId) { entries[index].read = true }
        client.changeMembership(change: .markRead(value: Array(rooms)))
    }

    private func start() {
        id = nextRequestId()
        next = nil
        replaces = true
        load()
    }

    private func stop() {
        id = 0
        client.closeInbox()
    }

    private func show(_ page: InboxPage) {
        entries = ((replaces ? [] : entries) + page.entries).distinct(by: \.eventId)
        replaces = false
        next = page.next
        loading = false
        problem = nil
        if page.entries.isEmpty, next != nil { load() }
    }
}
