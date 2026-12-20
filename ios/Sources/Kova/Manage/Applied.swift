import KovaCore

extension RoomSettings {
    func with(_ update: SettingsUpdate) -> RoomSettings {
        var next = self
        next.name = update.name
        next.topic = update.topic
        next.access = update.access
        next.allowedSpaces = update.allowedSpaces
        next.encrypted = update.encrypted
        next.history = update.history
        next.guests = update.guests ?? guests
        return next
    }

    // Only what the form edits. The rest may change while someone is typing.
    var content: RoomSettings {
        var next = self
        (next.canEdit, next.canManageChannels, next.canInvite, next.canUpgrade) = (false, false, false, false)
        (next.weakLevels, next.closedCalls, next.newestVersion) = ([], [], nil)
        return next
    }
}

extension Roles {
    func with(_ permission: Permission, _ level: Int64) -> Roles {
        var next = self
        next.permissions = permissions.map {
            $0.permission == permission ? PermissionLevel(permission: permission, level: level) : $0
        }
        return next
    }
}

extension EventLevels {
    func with(_ slot: LevelSlot, _ level: Int64?) -> EventLevels {
        var next = self
        switch slot {
        case .messages: next.messages = level ?? messages
        case .state: next.state = level ?? state
        case .members: next.members = level ?? members
        case .event(let type):
            next.events = events.filter { $0.event != type }
                + (level.map { [EventLevel(event: type, level: $0)] } ?? [])
        }
        return next
    }
}

extension Array where Element == ServerMember {
    func with(_ person: ServerMember, _ level: Int64) -> [ServerMember] {
        var changed = person
        changed.powerLevel = level
        return filter { $0.userId != person.userId } + (level == memberLevel ? [] : [changed])
    }
}
