import KovaCore
@testable import Kova

func sampleRoom(_ id: String, direct: Bool = false, unread: UInt32 = 0) -> RoomSummary {
    RoomSummary(
        id: id,
        name: id,
        isDirect: direct,
        isSpace: false,
        isVoice: false,
        encrypted: false,
        newcomersReadHistory: false,
        unreadMessages: unread,
        unreadMentions: 0,
        unreadIsEstimate: false,
        invited: false,
        invitedBy: nil,
        knocked: false,
        markedUnread: false,
        place: .normal,
        replacedBy: nil,
        replaces: nil,
        serverNotices: false,
        avatar: nil,
        callMembers: [],
        directUser: direct ? "@\(id):localhost" : nil,
        topic: "",
        address: nil,
        joinedMembers: 2,
        parentSpace: nil,
        rights: nil
    )
}

func sampleChannel(_ id: String, kind: ChannelKind = .room, depth: UInt8 = 0, voice: Bool = false) -> Channel {
    Channel(id: id, name: id, kind: kind, isVoice: voice, parent: "space", depth: depth)
}

extension RoomSummary {
    func with(_ change: (inout RoomSummary) -> Void) -> RoomSummary {
        var copy = self
        change(&copy)
        return copy
    }
}
