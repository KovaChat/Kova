import KovaCore
import SwiftUI

private let indentStep: CGFloat = 12
private let deepestIndent = 3

struct RoomsPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void

    var body: some View {
        let manage = state.may(\.manageRooms, in: model.id)
        let _ = state.rooms.view
        let channels = state.rooms.channelsOf(model.id)
        SettingsPage(
            "Rooms",
            hint: "The rooms and categories people see in the sidebar, in this order.",
            onBack: back
        ) {
            if manage {
                ActionRow("Room", detail: "A place to write or call.", action: "Create") { create(.room) }
                ActionRow("Category", detail: "Groups rooms in the sidebar.", action: "Create") { create(.category) }
            }
            SettingsGroup("In this order") {
                if channels.isEmpty { Note("No rooms here yet.") }
                ForEach(channels, id: \.id) { ChannelRow(state: state, model: model, channel: $0) }
            }
        }
    }

    private func create(_ kind: ChannelKind) {
        state.show(.create(CreateTarget(spaceId: model.id, parent: nil, kind: kind)))
    }
}

private struct ChannelRow: View {
    let state: AppState
    let model: ManageModel
    let channel: Channel

    var body: some View {
        let category = channel.kind == .category
        ListRow(
            channel.name,
            color: category ? Palette.textSecondary : Palette.text,
            onClick: { state.page = .roomSettings(id: channel.id, back: .roomSettings(id: model.id)) },
            leading: {
                Glyph(category ? Icons.chevronDown : channel.isVoice ? Icons.volume : Icons.channel, color: Palette.muted)
            },
            trailing: {
                if state.mayMove(channel.id, in: model.id) {
                    IconButton(Icons.chevronUp, "Move \(channel.name) up") { move(.up) }
                    IconButton(Icons.chevronDown, "Move \(channel.name) down") { move(.down) }
                    IconButton(Icons.delete, "Remove \(channel.name) from the space") {
                        state.show(.delete(spaceId: model.id, id: channel.id, name: channel.name, category: category))
                    }
                }
            }
        )
        .padding(.leading, indentStep * CGFloat(min(Int(channel.depth), deepestIndent)))
    }

    private func move(_ place: Place) {
        state.client.server(command: .moveChannel(spaceId: model.id, roomId: channel.id, place: place))
    }
}
