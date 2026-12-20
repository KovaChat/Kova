import KovaCore

let directMessages = "Direct messages"
let roomsTitle = "Rooms"

enum RailPlace: Hashable {
    case direct
    case rooms
    case space(String)

    var space: String? { if case .space(let id) = self { id } else { nil } }
}

struct RailItem: Equatable {
    var place: RailPlace
    var name: String
    var avatar: MediaRef?
    var unread: Bool
    var mentions: Int
}

struct RoomRow: Equatable {
    var id: String
    var name: String
    var direct = false
    var joined = false
    var unread = false
    var mentions = 0
    var muted = false
    var voice = false
    var live = false
    var note = ""
    var avatar: MediaRef?
    var directUser: String?
    var level = 0
}

struct Caller: Equatable {
    var roomId: String
    var userId: String
    var name: String
    var avatar: MediaRef?
    var level: Int
}

enum SidebarRow: Equatable {
    case inbox
    case devices(unread: Bool)
    case invites(count: Int)
    case header(String)
    case category(id: String, name: String, depth: Int)
    case parent(ParentSpace, name: String)
    case room(RoomRow)
    case caller(Caller)

    var key: String {
        switch self {
        case .inbox: "inbox"
        case .devices: "devices"
        case .invites: "invites"
        case .header(let title): "header \(title)"
        case .category(let id, _, _): "category \(id)"
        case .parent(let space, _): "parent \(space.id)"
        case .room(let room): room.id
        case .caller(let caller): "\(caller.roomId) \(caller.userId)"
        }
    }
}

struct InviteRow: Equatable {
    var room: RoomRow
    var kind: String
    var inviter: String?
}

struct Navigation: Equatable {
    var rail: [RailItem] = []
    var sidebar: [SidebarRow] = []
    var invites: [InviteRow] = []
    var joinHint = false
    var unnamed: [ParentSpace] = []
}

struct NavigationInput {
    var rooms: [RoomSummary]
    var spaces: [SpaceSummary]
    var channels: [Channel] = []
    var place = RailPlace.direct
    var showUnjoined = true
    var hideMuted = false
    var muted: Set<String> = []
    var offers: Set<String> = []
    var userId = ""
    var spaceNames: [String: String?] = [:]
}

func navigation(_ given: NavigationInput) -> Navigation {
    var input = given
    for index in input.rooms.indices where input.rooms[index].partner.map(input.offers.contains) == true {
        input.rooms[index].markedUnread = true
    }
    let byId = Dictionary(input.rooms.map { ($0.id, $0) }) { _, last in last }
    let spaces = withCategoryRooms(input.spaces, input.rooms)
    let home = homeRooms(input.rooms, byId, spaces)
    let people = home.filter { $0.invited || $0.isDirect }
    let loose = home.filter { !$0.invited && !$0.isDirect }
    var direct = railItem(.direct, directMessages, nil, people, input.muted)
    direct.unread = direct.unread || input.offers.contains(input.userId)
    let own = loose.isEmpty ? [direct] : [direct, railItem(.rooms, roomsTitle, nil, loose, input.muted)]
    let rail = own + spaces.map { space in
        railItem(.space(space.id), space.name, space.avatar, space.rooms.compactMap { byId[$0] }, input.muted)
    }
    let invited = input.rooms.filter(\.invited).map {
        InviteRow(room: roomRow($0, muted: input.muted.contains($0.id)), kind: inviteKind($0), inviter: $0.invitedBy)
    }
    let invites = invited.filter(\.room.direct) + invited.filter { !$0.room.direct }
    let rows = input.channels.filter { $0.kind == .room }
    let hint = input.place.space != nil && !rows.isEmpty && !rows.contains { byId[$0.id] != nil }
    var unnamed: [ParentSpace] = []
    var sidebar: [SidebarRow] = []
    switch input.place {
    case .direct:
        if !input.rooms.isEmpty {
            sidebar.append(.inbox)
            sidebar.append(.devices(unread: input.offers.contains(input.userId)))
        }
        if !invites.isEmpty { sidebar.append(.invites(count: invites.count)) }
        sidebar.addDirect(people, input.muted)
    case .rooms:
        sidebar.addRooms(loose, joinedSpaces(input.rooms, spaces), input, &unnamed)
    case .space:
        sidebar.addSpace(input.channels, byId, showUnjoined: input.showUnjoined || hint, muted: input.muted)
    }
    return Navigation(
        rail: rail,
        sidebar: input.hideMuted ? withoutMuted(sidebar) : sidebar,
        invites: invites,
        joinHint: hint,
        unnamed: unnamed
    )
}

private func inviteKind(_ room: RoomSummary) -> String {
    if room.isDirect { return "Direct message" }
    return room.isSpace ? "Space" : "Room"
}

private func joinedSpaces(_ rooms: [RoomSummary], _ spaces: [SpaceSummary]) -> Set<String> {
    Set(spaces.map(\.id)).union(rooms.filter { $0.isSpace && !$0.invited }.map(\.id))
}

private func withCategoryRooms(_ spaces: [SpaceSummary], _ rooms: [RoomSummary]) -> [SpaceSummary] {
    var owners: [String: Int] = [:]
    for (index, space) in spaces.enumerated() {
        for room in space.rooms { owners[room] = index }
    }
    var adopted: [Int: [String]] = [:]
    for room in rooms {
        guard let parent = room.parentSpace, let owner = owners[parent.id] else { continue }
        if !room.invited && !room.isSpace && owners[room.id] == nil {
            adopted[owner, default: []].append(room.id)
        }
    }
    return spaces.enumerated().map { index, space in
        guard let extra = adopted[index] else { return space }
        var grown = space
        grown.rooms += extra
        return grown
    }
}

private func homeRooms(
    _ rooms: [RoomSummary],
    _ byId: [String: RoomSummary],
    _ spaces: [SpaceSummary]
) -> [RoomSummary] {
    let inSpaces = Set(spaces.flatMap(\.rooms))
    return rooms.filter { room in
        let successor = room.replacedBy.flatMap { byId[$0] }
        let replaced = successor.map { !$0.invited && !$0.knocked } ?? false
        return !replaced
            && (room.invited || !room.isSpace && (room.isDirect || !inSpaces.contains(room.id)))
    }
}

private func railItem(
    _ place: RailPlace,
    _ name: String,
    _ avatar: MediaRef?,
    _ rooms: [RoomSummary],
    _ muted: Set<String>
) -> RailItem {
    let audible = rooms.filter { !muted.contains($0.id) }
    return RailItem(
        place: place,
        name: name,
        avatar: avatar,
        unread: audible.contains { $0.markedUnread || $0.unreadMessages > 0 },
        mentions: audible.reduce(0) { sum, room in
            let own = room.unreadMentions
            return sum + Int(room.isDirect ? max(own, room.unreadMessages) : own)
        }
    )
}
