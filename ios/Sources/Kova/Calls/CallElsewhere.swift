import KovaCore
import SwiftUI

private let shownFaces = 6

struct ElsewhereBar: View {
    let state: AppState
    let call: CallElsewhere

    var body: some View {
        HStack(spacing: Sizes.gap) {
            HStack(spacing: Sizes.gap) {
                Glyph(Icons.volume)
                VStack(alignment: .leading, spacing: 0) {
                    Line(state.placeName(call.roomId))
                    Line("On \(call.device)", style: .label)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(minHeight: Sizes.header)
            .pressable {
                state.page = nil
                state.openRoom(call.roomId)
            }
            .accessibilityElement(children: .combine)
            .accessibilityHint("Open the room")
            KovaButton("Move here") {
                state.withMicrophone { state.client.moveCall(roomId: call.roomId) }
            }
        }
        .padding(.leading, Sizes.padding)
        .padding(.trailing, Sizes.gap)
        .background(Palette.field.ignoresSafeArea(edges: .top))
    }
}

struct JoinSheet: View {
    let state: AppState
    let roomId: String
    let onClosed: () -> Void

    var body: some View {
        let people = state.people
        let members = (state.rooms.room(roomId)?.callMembers ?? []).filter { $0.userId != people.userId }
        let there = state.call.elsewhere.flatMap { $0.roomId == roomId ? $0.device : nil }
        Sheet(title: state.placeName(roomId), onClosed: onClosed) { sheet in
            HStack(spacing: Sizes.gap) {
                ForEach(members.prefix(shownFaces), id: \.userId) { member in
                    Avatar(member.userId, member.avatar, size: Sizes.avatarList)
                }
            }
            .padding(.horizontal, Sizes.fieldPadding)
            Note(
                members.isEmpty
                    ? "Nobody else is in the call."
                    : listed(members.map { people.name($0.userId, $0.name) }) ?? ""
            )
            MenuRow(
                Icons.phone,
                "Move here",
                detail: "The call moves over from \(there ?? "the other device")."
            ) {
                sheet.close { state.withMicrophone { state.client.moveCall(roomId: roomId) } }
            }
            MenuRow(
                Icons.add,
                "Use both",
                detail: "This device starts with microphone and sound off."
            ) {
                sheet.close { state.withMicrophone { state.client.joinCallBeside(roomId: roomId) } }
            }
        }
    }
}
