import KovaCore
import SwiftUI

let accesses: [(access: Access, title: String, detail: String)] = [
    (.inviteOnly, "Invite only", "People need an invite from an admin or moderator."),
    (.public, "Anyone with the link", "Anyone on any homeserver can join, no invite needed."),
    (.knock, "Ask to join", "Anyone can ask, and an admin or moderator lets them in."),
    (.serverMembers, "Members of another space", "People in a space you pick can join without an invite."),
]

struct SettingsDraft: Equatable {
    var access: Access
    var allowed: [String]
    var encrypted: Bool
    var history: History
    var guests: Bool
    var picture = AvatarChange.keep

    init(_ settings: RoomSettings) {
        access = settings.access
        allowed = settings.allowedSpaces
        encrypted = settings.encrypted
        history = settings.history
        guests = settings.guests
    }

    func update(_ name: String, _ topic: String) -> SettingsUpdate {
        SettingsUpdate(
            name: name, topic: topic, avatar: picture, access: access, allowedSpaces: allowed,
            encrypted: encrypted, history: history, guests: guests
        )
    }

    func limited(to settings: RoomSettings, _ may: (Right) -> Bool) -> SettingsDraft {
        var next = SettingsDraft(settings)
        if may(\.setAccess) { (next.access, next.allowed) = (access, allowed) }
        if may(\.setEncryption) { next.encrypted = encrypted }
        if may(\.setHistory) { next.history = history }
        if may(\.setGuests) { next.guests = guests }
        if may(\.setAvatar) { next.picture = picture }
        return next
    }

    var bySpace: Bool { access == .serverMembers || access == .knockOrServerMembers }
}

struct AllowedSpaces: View {
    let state: AppState
    let model: ManageModel
    @Binding var draft: SettingsDraft
    let editable: Bool

    var body: some View {
        let spaces = state.rooms.spaces.filter {
            $0.id != model.id && (editable || draft.allowed.contains($0.id))
        }
        if spaces.isEmpty {
            if editable { Note("You are in no other space yet.") }
        } else {
            Note("Spaces whose members can join")
            ForEach(spaces, id: \.id) { space in
                if editable {
                    CheckRow(space.name, checked: draft.allowed.contains(space.id)) { picked in
                        if picked {
                            draft.allowed.append(space.id)
                        } else {
                            draft.allowed.removeAll { $0 == space.id }
                        }
                    }
                } else {
                    ListRow(space.name)
                }
            }
            SwitchRow(
                "Other people can ask to join",
                on: draft.access == .knockOrServerMembers,
                allowed: editable
            ) { asks in
                draft.access = asks ? .knockOrServerMembers : .serverMembers
            }
        }
    }
}
