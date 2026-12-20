import KovaCore

private let roomWord = "@room"
private let wildcards: Set<Character> = ["*", "?"]

enum InboxRow: Equatable, Identifiable {
    case day(String)
    case room(key: String, id: String, name: String, unread: Bool)
    case entry(InboxEntry)

    var id: String {
        switch self {
        case .day(let label): "day \(label)"
        case .room(let key, _, _, _): "room \(key)"
        case .entry(let entry): entry.eventId
        }
    }
}

extension [InboxEntry] {
    func with(_ change: InboxChange) -> [InboxEntry] {
        switch change {
        case .added(let added):
            var next = filter { $0.eventId != added.eventId }
            let place = next.firstIndex { $0.timestampMs <= added.timestampMs } ?? next.endIndex
            next.insert(added, at: place)
            return next
        case .updated(let updated): return map { $0.eventId == updated.eventId ? updated : $0 }
        case .removed(let eventId): return filter { $0.eventId != eventId }
        case .reset(let page): return page.entries
        }
    }
}

// The oldest entry names the heading of a room, so a new entry above it moves nothing.
func inboxRows(_ entries: [InboxEntry], day: (UInt64) -> String) -> [InboxRow] {
    runs(entries) { day($0.timestampMs) }.flatMap { label, ofDay in
        [.day(label)] + runs(ofDay, \.roomId).flatMap { roomId, block in
            let heading = block.last.map {
                InboxRow.room(
                    key: $0.eventId, id: roomId, name: $0.roomName, unread: block.contains { !$0.read }
                )
            }
            return [heading].compactMap(\.self) + block.map(InboxRow.entry)
        }
    }
}

private func runs<Key: Equatable>(
    _ entries: [InboxEntry], _ key: (InboxEntry) -> Key
) -> [(Key, [InboxEntry])] {
    var found: [(Key, [InboxEntry])] = []
    for entry in entries {
        let next = key(entry)
        if let last = found.indices.last, found[last].0 == next {
            found[last].1.append(entry)
        } else {
            found.append((next, [entry]))
        }
    }
    return found
}

private func longestPart(_ keyword: String) -> String {
    let parts: [Substring] = keyword.split { wildcards.contains($0) }
    return parts.max { $0.count < $1.count }.map(String.init) ?? keyword
}

extension InboxReason {
    func markedWords(_ ownNames: [String]) -> [String] {
        switch self {
        case .mention, .reply: ownNames
        case .roomMention: [roomWord]
        case .keyword(let word): [longestPart(word)]
        case .direct, .message: []
        }
    }

    func note(nameShown: Bool) -> String? {
        switch self {
        case .mention: nameShown ? nil : "Mentions you"
        case .roomMention: "Mentions everyone"
        case .keyword(let word): "Keyword: \(word)"
        case .reply: "Reply to you"
        case .direct, .message: nil
        }
    }
}
