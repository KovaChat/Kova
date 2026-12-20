import KovaCore
import Testing
@testable import Kova

private func rights(_ allowed: Bool, _ change: (inout RoomRights) -> Void = { _ in }) -> RoomRights {
    var rights = RoomRights(
        sendMessages: allowed, sendStickers: allowed, sendPolls: allowed, vote: allowed, endPolls: allowed,
        react: allowed, redactOwn: allowed, redactOthers: allowed, pin: allowed, mentionRoom: allowed,
        call: allowed, invite: allowed, kick: allowed, ban: allowed, unban: allowed, setName: allowed,
        setTopic: allowed, setAvatar: allowed, setEncryption: allowed, setAccess: allowed, setGuests: allowed,
        setHistory: allowed, setAddresses: allowed, setServerAccess: allowed, setPolicyServer: allowed,
        setPowerLevels: allowed, setCustomRoles: allowed, upgrade: allowed, manageRooms: allowed, editEmoji: allowed,
        editSounds: allowed
    )
    change(&rights)
    return rights
}

struct RightsTests {
    @Test func unknownRightsHideNothing() {
        #expect(sampleRoom("a").may(\.kick))
        #expect(sampleRoom("a").writable)
        #expect(!sampleRoom("a").with { $0.rights = rights(false) }.writable)
        #expect(!sampleRoom("a").with { $0.replacedBy = "b" }.writable)
    }

    @Test func commandsThatAreNotAllowedAreNotSuggested() {
        let known = rights(true) { $0.kick = false }
        #expect(allowedCommands("kick", nil).map(\.name) == ["kick"])
        #expect(allowedCommands("kick", known).isEmpty)
        #expect(allowedCommands("topic", known).map(\.name) == ["topic"])
        #expect(CommandAction.kick(value: "@a:x").right == \RoomRights.kick)
        #expect(CommandAction.leave.right == nil)
    }

    @Test func onlyAllowedChangesOfADraftAreSent() {
        let settings = RoomSettings(
            name: "", topic: "", avatar: nil, access: .inviteOnly, allowedSpaces: [], encrypted: false,
            history: .members, isSpace: false, canEdit: true, canManageChannels: true, canInvite: true,
            weakLevels: [], closedCalls: [], guests: false, version: "12", newestVersion: nil, canUpgrade: true
        )
        var draft = SettingsDraft(settings)
        draft.access = .public
        draft.history = .anyone
        let now = rights(true) { $0.setAccess = false }
        let limited = draft.limited(to: settings) { now[keyPath: $0] }
        #expect(limited.access == .inviteOnly)
        #expect(limited.history == .anyone)
    }
}
