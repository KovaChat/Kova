import KovaCore
import Testing
@testable import Kova

private let dayLength: UInt64 = 100

private func entry(_ id: String, _ room: String, at time: UInt64, read: Bool = true) -> InboxEntry {
    InboxEntry(
        roomId: room, roomName: room, eventId: id, threadId: nil, senderId: "@bob:x", senderName: "Bob",
        senderAvatar: nil, text: "Hi", timestampMs: time, reason: .message, read: read
    )
}

private func shape(_ entries: [InboxEntry]) -> [String] {
    inboxRows(entries) { "day \($0 / dayLength)" }.map { row in
        switch row {
        case .day(let label): label
        case .room(_, let id, _, let unread): unread ? "\(id) unread" : id
        case .entry(let entry): entry.eventId
        }
    }
}

struct InboxTests {
    @Test func neighborsOfOneRoomShareABlockUntilTheDayChanges() {
        let entries = [
            entry("1", "a", at: 250), entry("2", "a", at: 240, read: false), entry("3", "b", at: 230),
            entry("4", "b", at: 150), entry("5", "a", at: 140),
        ]
        #expect(shape(entries) == ["day 2", "a unread", "1", "2", "b", "3", "day 1", "b", "4", "a", "5"])
    }

    @Test func aNewEntryAboveABlockKeepsItsHeading() {
        let before = [entry("2", "a", at: 240), entry("3", "a", at: 230)]
        let after = before.with(.added(value: entry("1", "a", at: 250)))
        let headings = { (entries: [InboxEntry]) in inboxRows(entries) { _ in "" }.prefix(2).map(\.id) }
        #expect(headings(before) == headings(after))
    }

    @Test func changesKeepTheOrderAndNeverDoubleAnEntry() {
        let known = [entry("1", "a", at: 250), entry("2", "a", at: 240), entry("3", "a", at: 230)]
        let ids = { (change: InboxChange) in known.with(change).map(\.eventId) }
        #expect(ids(.added(value: entry("n", "a", at: 240))) == ["1", "n", "2", "3"])
        #expect(ids(.added(value: entry("n", "a", at: 100))) == ["1", "2", "3", "n"])
        #expect(ids(.added(value: entry("3", "a", at: 260))) == ["3", "1", "2"])
        #expect(ids(.removed(value: "2")) == ["1", "3"])
        #expect(ids(.updated(value: entry("x", "a", at: 1))) == ["1", "2", "3"])
        #expect(known.with(.updated(value: entry("2", "a", at: 240, read: false)))[1].read == false)
        #expect(ids(.reset(value: InboxPage(entries: [], next: nil))).isEmpty)
    }

    @Test func theReasonShowsOnlyWhatTheTextDoesNotSay() {
        #expect(InboxReason.mention.note(nameShown: true) == nil)
        #expect(InboxReason.mention.note(nameShown: false) == "Mentions you")
        #expect(InboxReason.keyword(value: "aless*").note(nameShown: true) == "Keyword: aless*")
        #expect(InboxReason.keyword(value: "a*lessio?").markedWords([]) == ["lessio"])
        #expect(InboxReason.direct.markedWords(["Bob"]).isEmpty)
    }
}
