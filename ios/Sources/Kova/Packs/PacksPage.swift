import KovaCore
import SwiftUI

func packName(_ pack: ManagedPack) -> String {
    if let name = pack.name { return name }
    switch pack.pack {
    case .personal: return "Your emoji"
    case .room: return "Emoji pack"
    }
}

func audience(_ pack: ManagedPack) -> String {
    if pack.pack == .personal { return "Only you, in every room" }
    return pack.roomName.map { "For everyone in \($0)" } ?? "For everyone in the room"
}

struct PacksPage: View {
    let state: AppState
    let roomId: String?
    let onBack: () -> Void
    @State private var open: PackRef?
    @State private var last: PackRef?

    var body: some View {
        let shown = open ?? last
        SlidingPane(open: open != nil, onClose: { open = nil }) {
            PackList(state: state, roomId: roomId, back: onBack) { open = $0 }
        } above: {
            if let pack = state.packs.library?.packs.first(where: { $0.pack == shown }) {
                PackPage(state: state, pack: pack) { open = nil }
            } else {
                SettingsPage("Emoji pack", hint: nil, onBack: { open = nil }) { Note("This pack is gone.") }
            }
        }
        .onChange(of: open) { _, now in if let now { last = now } }
        .task(id: roomId) { state.packs.load(roomId) }
    }
}

private struct PackList: View {
    let state: AppState
    let roomId: String?
    let back: () -> Void
    let onOpen: (PackRef) -> Void
    @State private var creating = false

    private var hint: String {
        guard let roomId else { return "Your emoji and stickers, and the packs of your rooms and spaces." }
        let space = state.rooms.room(roomId)?.isSpace == true
        return "Emoji packs of this \(space ? "space" : "room"). Everyone here can use them."
    }

    var body: some View {
        SettingsPage(
            "Emoji",
            hint: hint,
            onBack: back
        ) {
            if let library = state.packs.library {
                ForEach(library.packs, id: \.pack) { pack in
                    ListRow(
                        packName(pack),
                        detail: count(pack),
                        onClick: { onOpen(pack.pack) },
                        leading: { PackPicture(pack: pack) },
                        trailing: { Glyph(Icons.chevronRight, color: Palette.muted) }
                    )
                }
                if !library.rooms.isEmpty {
                    MenuRow(Icons.add, "New pack") { creating = true }
                } else if library.packs.isEmpty {
                    Note("No emoji packs here yet.")
                }
            } else {
                Spinner().padding(Sizes.padding)
            }
        }
        .overlay {
            if creating {
                NewPackSheet(state: state, rooms: state.packs.library?.rooms ?? []) { creating = false }
            }
        }
    }
}

private extension PackList {
    func count(_ pack: ManagedPack) -> String {
        guard roomId == nil, let room = pack.roomName else { return "\(pack.entries.count) emoji" }
        return "\(pack.entries.count) in \(room)"
    }
}

private struct NewPackSheet: View {
    let state: AppState
    let rooms: [PackRoom]
    let onClosed: () -> Void
    @State private var name = ""
    @State private var chosen = 0

    var body: some View {
        Sheet(title: "New pack", onClosed: onClosed) { sheet in
            let create = {
                guard !name.trimmed.isEmpty, rooms.indices.contains(chosen) else { return }
                state.client.emoji(
                    command: .createPack(roomId: rooms[chosen].roomId, name: name.trimmed, image: nil)
                )
                sheet.close()
            }
            SheetForm("Create", enabled: !name.trimmed.isEmpty, onAccept: create) {
                Field(text: $name, "Pack name", onDone: create)
                KovaText("Who can use it? Everyone in the room or space you pick.", style: .label, color: Palette.muted)
                VStack(spacing: 0) {
                    ForEach(Array(rooms.enumerated()), id: \.element.roomId) { index, room in
                        RadioRow(room.name, selected: index == chosen) { chosen = index }
                    }
                }
            }
        }
    }
}

struct PackPicture: View {
    let pack: ManagedPack
    var size = Sizes.avatarTimeline

    var body: some View {
        Avatar(packName(pack), pack.avatar ?? pack.entries.first?.emoji.media, size: size, shape: .square)
    }
}
