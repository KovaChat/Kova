import KovaCore

typealias Right = KeyPath<RoomRights, Bool>

let notAllowedHere = "You don't have permission to do that in this room."

private let commandRights: [String: Right] = [
    "poll": \.sendPolls, "topic": \.setTopic, "invite": \.invite,
    "kick": \.kick, "ban": \.ban, "unban": \.unban,
]

extension SlashCommand {
    func allowed(_ rights: RoomRights?) -> Bool {
        commandRights[name].flatMap { rights?[keyPath: $0] } ?? true
    }
}

extension CommandAction {
    var right: Right? {
        switch self {
        case .poll: commandRights["poll"]
        case .topic: commandRights["topic"]
        case .invite: commandRights["invite"]
        case .kick: commandRights["kick"]
        case .ban: commandRights["ban"]
        case .unban: commandRights["unban"]
        default: nil
        }
    }
}

// Unknown rights hide nothing, the homeserver still refuses what isn't allowed.
extension RoomSummary {
    var writable: Bool { replacedBy == nil && may(\.sendMessages) }

    func may(_ right: Right) -> Bool { rights?[keyPath: right] ?? true }
}

extension AppState {
    func may(_ right: Right, in id: String) -> Bool { rooms.room(id)?.may(right) ?? true }

    func mayMove(_ id: String, in spaceId: String) -> Bool {
        may(\.manageRooms, in: rooms.channelsOf(spaceId).first { $0.id == id }?.parent ?? spaceId)
    }
}

extension ChatModel {
    var mayPin: Bool { room.rights?.pin ?? canPin }
    var mayRedactOthers: Bool { room.rights?.redactOthers ?? (members.listing?.canRedact == true) }
}
