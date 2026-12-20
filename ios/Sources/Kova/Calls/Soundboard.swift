import KovaCore
import SwiftUI
import UniformTypeIdentifiers

private let soundTypes = [.audio, .movie] + ["ogg", "oga", "opus", "flac", "webm", "mkv"].compactMap {
    UTType(filenameExtension: $0)
}
private let columns = 4
private let largeTextColumns = 2

private extension SoundPack {
    var key: String { "\(roomId) \(stateKey)" }
}

struct SoundPanel: View {
    let state: AppState
    let call: CallState

    var body: some View {
        let sounds = state.call.sounds
        VStack(spacing: 0) {
            Separator()
            if let editor = sounds.editor {
                SoundEditorView(state: state, editor: editor).id(ObjectIdentifier(editor))
            } else {
                Board(state: state, call: call, sounds: sounds)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Palette.surface.ignoresSafeArea(edges: .horizontal))
        .task(id: call.roomId) { sounds.load() }
    }
}

private struct Board: View {
    let state: AppState
    let call: CallState
    let sounds: SoundsModel
    @State private var picking = false
    @State private var target: SoundPlace?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if call.deafened { Note("Turn your sound on to play sounds.").padding(.top, Sizes.gap) }
                if let board = sounds.board {
                    ForEach(board.packs, id: \.key) { pack in
                        PackLabel(name: pack.name) { state.show(.soundPack(pack)) }
                        grid(pack)
                    }
                    if board.packs.isEmpty { Note("This room has no sounds yet.").padding(.top, Sizes.gap) }
                    if let place = sounds.newPlace {
                        if !board.packs.isEmpty { SectionLabel(state.placeName(board.roomId)) }
                        LazyVGrid(columns: cells, spacing: Sizes.gap) { add(place) }
                            .padding(.horizontal, Sizes.gap)
                    }
                } else {
                    Spinner().padding(Sizes.padding)
                }
            }
            .padding(.bottom, Sizes.gap)
        }
        .scrollBounceBehavior(.basedOnSize)
        .fileImporter(isPresented: $picking, allowedContentTypes: soundTypes) { result in
            guard case .success(let file) = result, let target else { return }
            Task {
                if let problem = await sounds.add(file, to: target) { state.toasts.error(problem) }
            }
        }
    }

    @Environment(\.dynamicTypeSize) private var textSize

    private var cells: [GridItem] {
        let count = textSize.isAccessibilitySize ? largeTextColumns : columns
        return Array(repeating: GridItem(.flexible(), spacing: Sizes.gap), count: count)
    }

    private func grid(_ pack: SoundPack) -> some View {
        let own = call.participants.first { $0.own }?.sound
        return LazyVGrid(columns: cells, spacing: Sizes.gap) {
            ForEach(pack.sounds, id: \.shortcode) { sound in
                SoundTile(
                    name: sound.name,
                    selected: own == sound.name,
                    dimmed: call.deafened,
                    onLongPress: { state.show(.soundMenu(sound, pack)) },
                    onTap: { if !call.deafened { state.client.playSound(sound: sound) } }
                ) {
                    SoundSymbol(emoji: sound.emoji, fallback: Icons.music)
                }
            }
            if pack.canEdit, let place = sounds.place(pack) { add(place) }
        }
        .padding(.horizontal, Sizes.gap)
    }

    private func add(_ place: SoundPlace) -> some View {
        SoundTile(name: "Add", onTap: {
            target = place
            picking = true
        }) {
            SoundSymbol(emoji: nil, fallback: Icons.add)
        }
        .accessibilityLabel("Add a sound")
    }
}

private struct PackLabel: View {
    let name: String
    let onClick: () -> Void

    var body: some View {
        HStack(spacing: Sizes.gap) {
            Line(name, style: .heading).frame(maxWidth: .infinity, alignment: .leading)
            Glyph(Icons.more, size: Sizes.avatarSmall, color: Palette.muted)
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .frame(minHeight: Sizes.row)
        .pressable(action: onClick)
        .accessibilityElement(children: .combine)
        .accessibilityHint("More")
        .accessibilityAddTraits(.isHeader)
    }
}

private struct SoundTile<Symbol: View>: View {
    let name: String
    var selected = false
    var dimmed = false
    var onLongPress: (() -> Void)?
    let onTap: () -> Void
    @ViewBuilder let symbol: () -> Symbol

    var body: some View {
        VStack(spacing: Sizes.gap / 2) {
            symbol()
            Line(name, style: .small.with(color: selected ? Palette.textBright : Palette.textSecondary))
        }
        .padding(.horizontal, Sizes.gap / 2)
        .padding(.vertical, Sizes.gap)
        .frame(maxWidth: .infinity)
        .background(selected ? Palette.selected : Palette.field, in: Shapes.small)
        .opacity(dimmed ? disabledOpacity : 1)
        .pressable(onLongPress: onLongPress, action: onTap)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}

struct SoundMenu: View {
    let state: AppState
    let sound: Sound
    let pack: SoundPack
    let onClosed: () -> Void

    var body: some View {
        let client = state.client
        Sheet(title: sound.name, onClosed: onClosed) { sheet in
            MenuRow(Icons.play, "Play for me only") {
                sheet.close { client.sounds(command: .previewSound(value: sound)) }
            }
            if pack.canEdit {
                MenuRow(Icons.edit, "Edit") { sheet.close { state.call.sounds.edit(sound, in: pack) } }
                MenuRow(Icons.delete, "Remove", danger: true) { sheet.close { remove() } }
            }
        }
    }

    private func remove() {
        guard let place = state.call.sounds.place(pack) else { return }
        state.show(
            .confirm(
                title: "Remove \(sound.name)?",
                accept: "Remove",
                hint: "Nobody can play it from \(pack.name) any more.",
                danger: true,
                onAccept: { state.client.sounds(command: .remove(place: place, shortcode: sound.shortcode)) }
            )
        )
    }
}

struct SoundPackMenu: View {
    let state: AppState
    let pack: SoundPack
    let onClosed: () -> Void

    var body: some View {
        let sounds = state.call.sounds
        let now = sounds.board?.packs.first { $0.key == pack.key } ?? pack
        Sheet(title: pack.name, onClosed: onClosed) { _ in
            SwitchRow("Use in every call", on: now.everywhere) { on in
                if let place = sounds.place(pack) {
                    state.client.sounds(command: .setEverywhere(place: place, on: on))
                }
            }
        }
    }
}
