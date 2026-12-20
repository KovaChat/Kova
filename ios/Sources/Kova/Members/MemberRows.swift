import KovaCore


enum MemberRow: Equatable {
    case group(title: String, count: Int)
    case person(Member, name: String)

    var key: String {
        switch self {
        case .group(let title, _): "group \(title)"
        case .person(let member, _): member.userId
        }
    }
}

func memberRows(
    _ members: [Member],
    presence: [String: PresenceInfo],
    nicknames: [String: String],
    query: String,
    roleName: (Int64) -> String
) -> [MemberRow] {
    let wanted = query.trimmed
    let found = members.map { (member: $0, name: nicknames[$0.userId] ?? $0.name) }.filter { person in
        wanted.isEmpty
            || person.name.localizedCaseInsensitiveContains(wanted)
            || person.member.name.localizedCaseInsensitiveContains(wanted)
            || person.member.userId.localizedCaseInsensitiveContains(wanted)
    }
    var titles: [String] = []
    var groups: [String: [(member: Member, name: String)]] = [:]
    for person in found {
        let title = roleName(person.member.powerLevel)
        if groups[title] == nil { titles.append(title) }
        groups[title, default: []].append(person)
    }
    var rows: [MemberRow] = []
    for title in titles {
        let people = groups[title] ?? []
        rows.append(.group(title: title, count: people.count))
        let online = people.filter { isOnline(presence[$0.member.userId]) }
        let away = people.filter { !isOnline(presence[$0.member.userId]) }
        rows += (online + away).map { .person($0.member, name: $0.name) }
    }
    return rows
}

func roleName(_ level: Int64, _ roles: Roles?) -> String {
    if let custom = roles?.custom.first(where: { $0.level == level }) { return custom.name }
    if level >= adminLevel { return "Admin" }
    if level == moderatorLevel { return "Moderator" }
    if level == 0 { return "Member" }
    return "Level \(level)"
}

func isOnline(_ info: PresenceInfo?) -> Bool { info.map { $0.presence != .offline } ?? false }
