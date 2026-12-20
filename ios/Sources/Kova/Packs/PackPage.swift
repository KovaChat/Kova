import KovaCore
import SwiftUI

private let cell: CGFloat = 76
private let emojiSize: CGFloat = 40
private let searchFrom = 20

struct PackPage: View {
    let state: AppState
    let pack: ManagedPack
    let back: () -> Void
    @State private var marked: Set<String> = []
    @State private var query = ""
    @State private var chosen: PackEntry?
    @State private var copying: Bool?
    @State private var more = false
    @State private var adding = false
    @State private var picking = false

    private var selected: [String] { pack.entries.map(\.shortcode).filter { marked.contains($0) } }

    private var found: [PackEntry] {
        let wanted = query.trimmed
        guard !wanted.isEmpty else { return pack.entries }
        return pack.entries.filter {
            $0.shortcode.localizedCaseInsensitiveContains(wanted)
                || $0.image.body?.localizedCaseInsensitiveContains(wanted) == true
        }
    }

    var body: some View {
        let model = state.packs
        let ref = pack.pack
        SettingsPage(packName(pack), hint: nil, onBack: back) {
            if pack.editable { IconButton(Icons.more, "More") { more = true } }
        } content: {
            top
            if let progress = model.progress { Note(progress) }
            if marked.isEmpty {
                if pack.entries.count >= searchFrom {
                    Field(text: $query, "Search this pack", keyboard: .search, icon: Icons.search)
                        .padding(Sizes.gap)
                }
            } else {
                selection
            }
            grid
        }
        .uploadImporter($adding, types: [.image], several: true) { model.upload(pack, $0) }
        .picturePicker($picking, toasts: state.toasts) { model.edit(ref, [.setAvatar(value: $0)]) }
        .overlay {
            if let entry = chosen {
                EntrySheet(state: state, pack: pack, entry: entry) { chosen = nil }
            }
            if let move = copying {
                CopySheet(state: state, from: ref, codes: selected, move: move) {
                    copying = nil
                    marked = []
                }
            }
            if more {
                PackMenu(state: state, pack: pack, onPicture: { picking = true }, onDeleted: back) { more = false }
            }
        }
        .onChange(of: ref) { _, _ in
            marked = []
            query = ""
            chosen = nil
            copying = nil
        }
    }

    @ViewBuilder private var top: some View {
        HStack(spacing: Sizes.padding) {
            let picture = PackPicture(pack: pack, size: Sizes.avatarCard)
            if pack.editable {
                Button { picking = true } label: { picture }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Change picture")
            } else {
                picture
            }
            VStack(alignment: .leading, spacing: 0) {
                KovaText(packName(pack), style: .title, lines: 2)
                KovaText(audience(pack), style: .label, color: Palette.muted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(Sizes.gap)
        if pack.editable {
            KovaButton("Add images", kind: .primary, icon: Icons.add, wide: true) { adding = true }
                .padding(Sizes.gap)
        }
        if pack.pack != .personal {
            SwitchRow("Use in every room", on: pack.enabledGlobally) {
                state.client.emoji(command: .enablePack(pack: pack.pack, on: $0))
            }
        }
    }

    private var selection: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 0) {
                IconButton(Icons.close, "Clear the selection") { marked = [] }
                Line("\(marked.count) selected").frame(maxWidth: .infinity, alignment: .leading)
                IconButton(Icons.copy, "Copy to") { copying = false }
                if pack.editable {
                    IconButton(Icons.folderMove, "Move to") { copying = true }
                    IconButton(Icons.delete, "Delete", color: Palette.error, onClick: askDelete)
                }
            }
        }
        .background(Palette.field, in: Shapes.small)
        .padding(Sizes.gap)
    }

    @ViewBuilder private var grid: some View {
        let shown = found
        if shown.isEmpty {
            Note(query.trimmed.isEmpty ? pack.editable ? "No emoji yet. Tap Add images." : "This pack is empty." : "No emoji match.")
        }
        LazyVGrid(columns: [GridItem(.adaptive(minimum: cell), spacing: 0)], spacing: 0) {
            ForEach(shown, id: \.shortcode) { entry in
                let code = entry.shortcode
                let picked = marked.contains(code)
                VStack(spacing: Sizes.gap / 2) {
                    EntryPicture(entry: entry, size: emojiSize)
                    Line(code, style: .small)
                }
                .padding(Sizes.gap / 2)
                .frame(maxWidth: .infinity, minHeight: cell)
                .background(picked ? Palette.selected : .clear, in: Shapes.small)
                .overlay(alignment: .topLeading) {
                    if !marked.isEmpty { CheckMark(checked: picked) }
                }
                .contentShape(Rectangle())
                .pressable(onLongPress: { toggle(code) }) {
                    if marked.isEmpty { chosen = entry } else { toggle(code) }
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(code)
                .accessibilityAddTraits(picked ? [.isButton, .isSelected] : .isButton)
            }
        }
    }

    private func toggle(_ code: String) {
        if marked.contains(code) { marked.remove(code) } else { marked.insert(code) }
    }

    private func askDelete() {
        let codes = selected
        state.show(
            .confirm(
                title: "Delete \(codes.count) emoji for everyone?",
                accept: "Delete",
                hint: "This can't be undone.",
                danger: true,
                onAccept: {
                    state.packs.edit(pack.pack, [.remove(value: codes)])
                    marked = []
                }
            )
        )
    }
}

struct EntryPicture: View {
    let entry: PackEntry
    let size: CGFloat

    var body: some View {
        if let media = entry.emoji.media {
            Emoticon(media: media, alt: entry.shortcode, size: size).frame(width: size, height: size)
        } else {
            Glyph(Icons.image, color: Palette.muted).frame(width: size, height: size)
        }
    }
}
