import KovaCore
import SwiftUI

private let upgradeHint =
    "The old one closes and stays readable. People follow with one tap, and you can't go back."

struct Version: View {
    let state: AppState
    let model: ManageModel
    let settings: RoomSettings

    var body: some View {
        let title = "Version \(settings.version)"
        if let newer = settings.newestVersion, state.may(\.upgrade, in: model.id) {
            ActionRow(
                title,
                detail: "A newer version is available. An upgrade makes a new one and moves people over.",
                action: "Upgrade"
            ) {
                state.show(.confirm(
                    title: "Upgrade \(settings.name)?",
                    accept: "Upgrade",
                    hint: upgradeHint,
                    onAccept: { state.client.room(command: .upgrade(roomId: model.id, version: newer)) }
                ))
            }
        } else {
            ListRow(title, detail: "This is how the homeserver handles it. Nothing to do here.")
        }
    }
}

struct Repairs: View {
    let state: AppState
    let model: ManageModel
    let settings: RoomSettings

    var body: some View {
        let weak = settings.weakLevels.filter { state.may(\.setPowerLevels, in: $0) }
        let closed = settings.closedCalls.filter { state.may(\.setPowerLevels, in: $0) }
        if !weak.isEmpty {
            ActionRow(
                "Moderators can change roles and encryption \(whereOf(weak)).",
                detail: "Only admins should be able to do that.",
                action: "Fix permissions"
            ) { model.send(.repairLevels(value: weak)) }
        }
        if !closed.isEmpty {
            ActionRow(
                "Members can't join calls \(whereOf(closed)).",
                detail: "On this homeserver an admin has to allow it.",
                action: "Allow calls"
            ) { model.send(.allowCalls(value: closed)) }
        }
    }

    private func whereOf(_ rooms: [String]) -> String {
        if !model.space { return "here" }
        return rooms.count == 1 ? "in 1 room" : "in \(rooms.count) rooms"
    }
}
