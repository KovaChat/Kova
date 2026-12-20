import KovaCore

private let maxResults = 60
private let exactScore = 4
private let prefixScore = 3
private let wordScore = 2
private let insideScore = 1
private let separators: Set<Character> = [" ", "-", "_", ".", ":", "@", "#", "/"]

enum FoundKind { case room, direct, space, person }

struct Found: Equatable {
    var kind: FoundKind
    var id: String
    var title: String
    var detail: String
    var avatar: MediaRef?
    var seed: String
    var unread = ""
    var keys: [String]

    init(
        _ kind: FoundKind,
        _ id: String,
        _ title: String,
        _ detail: String,
        avatar: MediaRef? = nil,
        seed: String? = nil,
        unread: String = "",
        keys: [String]? = nil
    ) {
        self.kind = kind
        self.id = id
        self.title = title
        self.detail = detail
        self.avatar = avatar
        self.seed = seed ?? id
        self.unread = unread
        self.keys = keys ?? [title]
    }
}

func findable(
    _ rooms: [RoomSummary],
    _ spaces: [SpaceSummary],
    _ people: [Person],
    _ nicknames: [String: String]
) -> [Found] {
    var homes: [String: String] = [:]
    for space in spaces {
        for room in space.rooms where homes[room] == nil { homes[room] = space.name }
    }
    var known = Set<String>()
    var entries: [Found] = []
    for room in rooms where !room.isSpace && !room.invited {
        let user = room.directUser
        let nickname = user.flatMap { nicknames[$0] }
        if let user { known.insert(user) }
        let count = max(room.unreadMentions, room.unreadMessages)
        entries.append(Found(
            room.isDirect ? .direct : .room,
            room.id,
            nickname ?? room.name,
            room.isDirect ? user ?? room.name : homes[room.id] ?? "Home",
            avatar: room.avatar,
            seed: user ?? room.id,
            unread: count > 0 ? String(count) : "",
            keys: [room.name, nickname, user].compactMap(\.self)
        ))
    }
    for space in spaces {
        entries.append(Found(.space, space.id, space.name, "Space", avatar: space.avatar))
    }
    for person in people where known.insert(person.userId).inserted {
        let nickname = nicknames[person.userId]
        entries.append(Found(
            .person,
            person.userId,
            nickname ?? person.name,
            person.userId,
            avatar: person.avatar,
            keys: [person.name, nickname, person.userId].compactMap(\.self)
        ))
    }
    return entries
}

func find(_ entries: [Found], _ typed: String) -> [Found] {
    let query = typed.trimmingCharacters(in: .whitespacesAndNewlines)
    let kinds: Set<FoundKind>? = switch query.first {
    case "#": [.room]
    case "@": [.direct, .person]
    case "*": [.space]
    default: nil
    }
    let words = kinds == nil ? query : String(query.dropFirst())
    let scored = entries.filter { kinds?.contains($0.kind) ?? true }.compactMap { entry -> (Found, Int)? in
        let best = entry.keys.map { score($0, words) }.max() ?? 0
        return best > 0 || words.isEmpty ? (entry, best) : nil
    }
    return scored.enumerated()
        .sorted { ($0.element.1, $1.offset) > ($1.element.1, $0.offset) }
        .prefix(maxResults)
        .map(\.element.0)
}

private func score(_ key: String, _ query: String) -> Int {
    if query.isEmpty { return 0 }
    if key.caseInsensitiveCompare(query) == .orderedSame { return exactScore }
    if key.range(of: query, options: [.caseInsensitive, .anchored]) != nil { return prefixScore }
    let words = key.split(omittingEmptySubsequences: false) { separators.contains($0) }
    if words.contains(where: { $0.range(of: query, options: [.caseInsensitive, .anchored]) != nil }) {
        return wordScore
    }
    return key.range(of: query, options: .caseInsensitive) != nil ? insideScore : 0
}
