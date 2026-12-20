import KovaCore
import SwiftUI

struct DeletePrompt: View {
    let state: AppState
    let spaceId: String
    let id: String
    let name: String
    let category: Bool
    let onClosed: () -> Void
    @State private var leave = true

    var body: some View {
        Prompt(
            "Delete \(name)?",
            accept: "Delete",
            hint: category
                ? "The category and the rooms in it are gone from the space for everyone. People already in those rooms keep them."
                : "The room is removed from the space for everyone. Its messages stay with the people already in it.",
            danger: true,
            onAccept: {
                state.client.server(command: .deleteChannel(spaceId: spaceId, roomId: id, leave: leave))
                if case .roomSettings(id, let back) = state.page { state.page = back }
                onClosed()
            },
            onClose: onClosed
        ) {
            SwitchRow(category ? "Also leave the category" : "Also leave the room", on: leave) { leave = $0 }
        }
    }
}

struct LeaveSpacePrompt: View {
    let state: AppState
    let id: String
    let name: String
    let onClosed: () -> Void
    @State private var rooms = true

    var body: some View {
        Prompt(
            "Leave \(name)?",
            accept: "Leave",
            hint: "You can join again later if the space is public or someone invites you.",
            danger: true,
            onAccept: {
                state.client.server(command: .leaveServer(spaceId: id, leaveChannels: rooms))
                onClosed()
            },
            onClose: onClosed
        ) {
            SwitchRow("Also leave all of its rooms", on: rooms) { rooms = $0 }
        }
    }
}
