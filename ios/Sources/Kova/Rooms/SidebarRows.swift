import KovaCore

let unreadDot = "\u{2022}"
private let favorites = "Favorites"
private let lowPriority = "Low priority"

private struct ParentGroup {
    let parent: ParentSpace
    let name: String
    var members: [RoomSummary]
}

extension Array where Element == SidebarRow {
    mutating func addDirect(_ rooms: [RoomSummary], _ muted: Set<String>) {
        addPlaced(rooms, .favourite, favorites, muted)
        addPlaced(rooms, .normal, directMessages, muted)
        addPlaced(rooms, .lowPriority, lowPriority, muted)
    }

    mutating func addRooms(
        _ rooms: [RoomSummary],
        _ joined: Set<String>,
        _ input: NavigationInput,
        _ unnamed: inout [ParentSpace]
    ) {
        addPlaced(rooms, .favourite, favorites, input.muted)
        var loose: [RoomSummary] = []
        var order: [String] = []
        var parents: [String: ParentGroup] = [:]
        for room in rooms where room.place == .normal {
            let parent = room.parentSpace.flatMap { joined.contains($0.id) ? nil : $0 }
            let name = parent.flatMap { input.spaceNames[$0.id] ?? nil }
            guard let parent, let name else {
                if let parent, !input.spaceNames.keys.contains(parent.id),
                   !unnamed.contains(where: { $0.id == parent.id }) {
                    unnamed.append(parent)
                }
                loose.append(room)
                continue
            }
            if parents[parent.id] == nil {
                order.append(parent.id)
                parents[parent.id] = ParentGroup(parent: parent, name: name, members: [])
            }
            parents[parent.id]?.members.append(room)
        }
        let first = isEmpty
        addGroup(roomsTitle, loose, input.muted)
        if first, !loose.isEmpty { removeFirst() }
        let groups = order.compactMap { parents[$0] }.enumerated().sorted {
            ($0.element.name.lowercased(), $0.offset) < ($1.element.name.lowercased(), $1.offset)
        }
        for (_, group) in groups {
            append(.parent(group.parent, name: group.name))
            for room in group.members { addRoom(room, level: 0, input.muted) }
        }
        addPlaced(rooms, .lowPriority, lowPriority, input.muted)
    }

    mutating func addSpace(
        _ channels: [Channel],
        _ byId: [String: RoomSummary],
        showUnjoined: Bool,
        muted: Set<String>
    ) {
        let joined = channels.compactMap { byId[$0.id] }
        addPlaced(joined, .favourite, favorites, muted)
        let firstCategory = channels.firstIndex { $0.kind == .category }
        let loose = firstCategory.map { [Channel](channels[..<$0]) } ?? channels
        for (title, voice) in [("Text", false), ("Voice", true)] {
            let start = count
            for channel in loose where channel.isVoice == voice {
                addChannel(channel, byId, showUnjoined, muted)
            }
            if count > start { insert(.header(title), at: start) }
        }
        for channel in channels.dropFirst(loose.count) {
            if channel.kind == .category {
                append(.category(id: channel.id, name: channel.name, depth: Int(channel.depth)))
            } else {
                addChannel(channel, byId, showUnjoined, muted)
            }
        }
        addPlaced(joined, .lowPriority, lowPriority, muted)
    }

    private mutating func addChannel(
        _ channel: Channel,
        _ byId: [String: RoomSummary],
        _ showUnjoined: Bool,
        _ muted: Set<String>
    ) {
        let level = Swift.max(Int(channel.depth) - 1, 0)
        guard let room = byId[channel.id] else {
            if showUnjoined {
                append(.room(RoomRow(id: channel.id, name: channel.name, voice: channel.isVoice, level: level)))
            }
            return
        }
        let replaced = room.replacedBy.map { byId[$0] != nil } ?? false
        if room.place == .normal && !replaced { addRoom(room, level: level, muted) }
    }

    private mutating func addPlaced(
        _ rooms: [RoomSummary],
        _ place: RoomPlace,
        _ title: String,
        _ muted: Set<String>
    ) {
        addGroup(title, rooms.filter { !$0.invited && $0.place == place }, muted)
    }

    private mutating func addGroup(_ title: String, _ rooms: [RoomSummary], _ muted: Set<String>) {
        guard !rooms.isEmpty else { return }
        append(.header(title))
        for room in rooms { addRoom(room, level: 0, muted) }
    }

    private mutating func addRoom(_ room: RoomSummary, level: Int, _ muted: Set<String>) {
        var row = roomRow(room, muted: muted.contains(room.id))
        row.level = level
        append(.room(row))
        for member in room.callMembers {
            append(.caller(Caller(
                roomId: room.id, userId: member.userId, name: member.name, avatar: member.avatar, level: level
            )))
        }
    }
}

func withoutMuted(_ rows: [SidebarRow]) -> [SidebarRow] {
    var hiding = false
    let shown = rows.filter { row in
        switch row {
        case .room(let room): hiding = room.muted
        case .caller: break
        default: hiding = false
        }
        return !hiding
    }
    return shown.indices.compactMap { index in
        guard case .header = shown[index] else { return shown[index] }
        let next = shown.indices.contains(index + 1) ? shown[index + 1] : nil
        if case .room = next { return shown[index] }
        return nil
    }
}

func roomRow(_ room: RoomSummary, muted: Bool) -> RoomRow {
    let note: String
    if room.knocked {
        note = "Asked"
    } else if !room.callMembers.isEmpty {
        note = String(room.callMembers.count)
    } else if !muted && room.unreadMentions > 0 {
        note = "@\(room.unreadMentions)"
    } else if !muted && room.unreadMessages > 0 {
        note = room.unreadIsEstimate ? unreadDot : String(room.unreadMessages)
    } else {
        note = room.markedUnread ? unreadDot : ""
    }
    return RoomRow(
        id: room.id,
        name: room.name,
        direct: room.isDirect,
        joined: !room.invited && !room.knocked,
        unread: room.markedUnread || !muted && room.unreadMessages > 0,
        mentions: muted ? 0 : Int(room.unreadMentions),
        muted: muted,
        voice: room.isVoice,
        live: !room.callMembers.isEmpty,
        note: note,
        avatar: room.avatar,
        directUser: room.directUser
    )
}
