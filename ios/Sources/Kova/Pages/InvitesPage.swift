import KovaCore
import SwiftUI

struct InvitesPage: View {
    let state: AppState
    let onBack: () -> Void

    var body: some View {
        let invites = state.rooms.view.navigation.invites
        let groups = [
            ("Direct messages", invites.filter(\.room.direct)),
            ("Rooms and spaces", invites.filter { !$0.room.direct }),
        ]
        ListPane("Invites", onBack: onBack) {
            if invites.isEmpty { Note("No invites right now.") }
            ForEach(groups, id: \.0) { title, shown in
                if !shown.isEmpty {
                    SectionLabel(title)
                    ForEach(shown, id: \.room.id) { InviteCard(state: state, invite: $0) }
                }
            }
        }
    }
}

private struct InviteCard: View {
    let state: AppState
    let invite: InviteRow

    var body: some View {
        let room = invite.room
        let from = invite.inviter.map { state.people.name($0, localPart($0)) }
        let blocked = invite.inviter.flatMap { state.blocks.person($0) } ?? state.blocks.room(room.id)
        VStack(alignment: .leading, spacing: Sizes.gap) {
            HStack(spacing: Sizes.fieldPadding) {
                Avatar(room.directUser ?? room.id, room.avatar, size: Sizes.avatarRail)
                VStack(alignment: .leading, spacing: 0) {
                    KovaText(room.name, style: .strong, lines: 2)
                    KovaText(
                        from.map { "\(invite.kind), from \($0)" } ?? invite.kind,
                        style: .label,
                        color: Palette.muted
                    )
                }
            }
            if let blocked { KovaText(blocked, style: .label, color: Palette.error) }
            if state.rooms.view.joining.contains(room.id) {
                Line("Joining", color: Palette.muted)
            } else {
                HStack(spacing: Sizes.gap) {
                    KovaButton("Accept", kind: .primary) { state.openRoom(room.id) }
                    KovaButton("Decline") { state.client.changeMembership(change: .leave(value: room.id)) }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(Sizes.fieldPadding)
    }
}
