import KovaCore

let adminLevel: Int64 = 100
let moderatorLevel: Int64 = 50
let memberLevel: Int64 = 0
private let everyone = "*"
private let lowestRole: Int64 = 1
private let highestRole: Int64 = 99
private let serverForbidden: Set<Character> = [" ", "/", "@", "#"]

struct Spread {
    let highest: Int64
    let mixed: Bool
}

func roleOptions(_ roles: Roles?) -> [(level: Int64, name: String)] {
    let standard: [(level: Int64, name: String)] = [
        (adminLevel, "Admin"), (moderatorLevel, "Moderator"), (memberLevel, "Member"),
    ]
    let all = standard + (roles?.custom ?? []).map { ($0.level, $0.name) }
    return all.enumerated()
        .sorted { ($0.element.level, $1.offset) > ($1.element.level, $0.offset) }
        .map(\.element)
}

func levelAbove(_ roles: Roles?, _ level: Int64) -> Int64? {
    roleOptions(roles).map(\.level).filter { $0 > level }.min()
}

func spreadOf(_ found: SpacePermission) -> Spread? {
    found.levels.map(\.level).max().map { Spread(highest: $0, mixed: found.level == nil) }
}

func roleProblem(_ name: String, _ level: String, _ known: [CustomRole]) -> String? {
    let wanted = Int64(level)
    if name.isEmpty { return "Give the role a name." }
    guard let wanted else { return "The level must be a whole number." }
    if !(lowestRole...highestRole).contains(wanted) { return "The level must be between 1 and 99." }
    if wanted == moderatorLevel { return "Level 50 is already the Moderator role." }
    if known.contains(where: { $0.level == wanted }) { return "Another role already has this level." }
    if known.contains(where: { $0.name.caseInsensitiveCompare(name) == .orderedSame }) {
        return "Another role already has this name."
    }
    return nil
}

extension ServerAccess {
    var forEveryone: Bool { allowed.contains(everyone) }

    func with(_ server: String, allow: Bool, own: String) -> ServerAccess? {
        let wanted = server.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if wanted.isEmpty || wanted.contains(where: serverForbidden.contains) { return nil }
        var next = self
        if allow {
            next.allowed = ((forEveryone ? [own] : allowed) + [wanted]).distinct(by: \.self)
        } else {
            next.denied = (denied + [wanted]).distinct(by: \.self)
        }
        return next
    }

    func without(_ server: String, allow: Bool) -> ServerAccess {
        var next = self
        if allow {
            let left = allowed.filter { $0 != server }
            next.allowed = left.isEmpty ? [everyone] : left
        } else {
            next.denied = denied.filter { $0 != server }
        }
        return next
    }
}

func permissionText(_ permission: Permission, space: Bool) -> (title: String, detail: String) {
    switch permission {
    case .sendMessages:
        ("Send messages", space ? "Write in every room of this space." : "Write messages and send files.")
    case .mentionEveryone: ("Mention everyone", "Notify the whole room with @room.")
    case .pinMessages: ("Pin messages", space ? "Pin and unpin in any room." : "Pin and unpin messages.")
    case .redactOthers: ("Delete messages", "Remove messages from other people.")
    case .invite: ("Invite people", space ? "Send invites to the space." : "Send invites to this room.")
    case .kick:
        ("Remove people", space ? "Kick people out of the space." : "Kick people out of this room.")
    case .ban: ("Ban people", "Ban and unban people.")
    case .changeSettings:
        space
            ? ("Change space settings", "Edit the name, topic and access.")
            : ("Change room settings", "Edit the name, topic, access and encryption.")
    case .manageChannels: ("Manage rooms", "Create, move and remove rooms.")
    case .manageRoles: ("Manage roles", "Change roles and these permissions.")
    case .joinCalls: ("Join calls", "Join voice and video calls.")
    }
}

func eventTitle(_ type: String) -> String? {
    switch type {
    case "m.room.name": "Name"
    case "m.room.topic": "Topic"
    case "m.room.avatar": "Image"
    case "m.room.canonical_alias": "Main address"
    case "m.room.join_rules": "Who can join"
    case "m.room.history_visibility": "Who can read old messages"
    case "m.room.power_levels": "Roles and permissions"
    case "m.room.encryption": "Encryption"
    case "m.room.server_acl": "Blocked homeservers"
    case "m.room.tombstone": "Upgrades"
    case "m.room.pinned_events": "Pinned messages"
    case "m.space.child": "Rooms of the space"
    case "m.reaction": "Reactions"
    case "m.room.redaction": "Deleting messages"
    default: nil
    }
}
