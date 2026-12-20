import KovaCore
import SwiftUI

private let previewSize: CGFloat = 96
private let usages: [(PackUsage, String)] = [
    (.emoticon, "Emoji"),
    (.sticker, "Stickers"),
    (.both, "Emoji and stickers"),
]

struct PackMenu: View {
    let state: AppState
    let pack: ManagedPack
    let onPicture: () -> Void
    let onDeleted: () -> Void
    let onClosed: () -> Void
    @State private var renaming = false
    @State private var name = ""

    var body: some View {
        Sheet(
            title: renaming ? "Rename the pack" : packName(pack),
            onBack: renaming ? { renaming = false } : nil,
            onClosed: onClosed
        ) { sheet in
            if renaming {
                let rename = {
                    guard !name.trimmed.isEmpty else { return }
                    state.packs.edit(pack.pack, [.rename(value: name.trimmed)])
                    sheet.close()
                }
                SheetForm("Save", enabled: !name.trimmed.isEmpty, onAccept: rename) {
                    Field(text: $name, "Pack name", focused: true, onDone: rename)
                }
            } else {
                choices(sheet)
            }
        }
    }

    @ViewBuilder private func choices(_ sheet: SheetScope) -> some View {
        MenuRow(Icons.edit, "Rename", opens: true) {
            name = pack.name ?? ""
            renaming = true
        }
        MenuRow(Icons.image, "Change picture") { sheet.close(then: onPicture) }
        SectionLabel("Use as")
        ForEach(usages, id: \.1) { usage, label in
            RadioRow(label, selected: pack.usage == usage) {
                state.packs.edit(pack.pack, [.setUsage(value: usage)])
            }
        }
        if pack.pack != .personal {
            MenuDivider()
            MenuRow(Icons.delete, "Delete pack", danger: true) { sheet.close(then: askDelete) }
        }
    }

    private func askDelete() {
        state.show(
            .confirm(
                title: "Delete this pack and all its emoji for everyone?",
                accept: "Delete",
                hint: "This can't be undone.",
                danger: true,
                onAccept: {
                    state.packs.edit(pack.pack, [.delete])
                    onDeleted()
                }
            )
        )
    }
}

struct EntrySheet: View {
    let state: AppState
    let pack: ManagedPack
    let entry: PackEntry
    let onClosed: () -> Void
    @State private var code: String
    @State private var words: String
    @State private var copying = false
    @State private var replacing = false

    init(state: AppState, pack: ManagedPack, entry: PackEntry, onClosed: @escaping () -> Void) {
        self.state = state
        self.pack = pack
        self.entry = entry
        self.onClosed = onClosed
        _code = State(initialValue: entry.shortcode)
        _words = State(initialValue: entry.image.body ?? "")
    }

    var body: some View {
        if copying {
            CopySheet(state: state, from: pack.pack, codes: [entry.shortcode], move: false, onClosed: onClosed)
        } else {
            Sheet(onClosed: onClosed) { sheet in
                EntryPicture(entry: entry, size: previewSize)
                    .frame(maxWidth: .infinity)
                    .padding(Sizes.gap)
                if pack.editable {
                    form(sheet)
                } else {
                    KovaText(":\(entry.shortcode):", style: .title, align: .center)
                        .frame(maxWidth: .infinity)
                    if !words.isEmpty { Note(words) }
                }
                rows(sheet)
            }
            .picturePicker($replacing, toasts: state.toasts) { path in
                state.packs.edit(pack.pack, [.replaceImage(shortcode: entry.shortcode, path: path)])
                onClosed()
            }
        }
    }

    private var typed: String { code.trimmed.trimmingCharacters(in: [":"]) }

    private var problem: String? {
        guard typed != entry.shortcode else { return nil }
        let taken = pack.entries.contains { $0.shortcode == typed }
        return problemText(shortcodeProblem(code: typed, taken: taken), typed)
    }

    private var edits: [PackEdit] {
        var edits: [PackEdit] = []
        if words.trimmed != entry.image.body ?? "" {
            edits.append(.setBody(shortcode: entry.shortcode, body: words.trimmed))
        }
        if typed != entry.shortcode { edits.append(.renameEmoji(from: entry.shortcode, to: typed)) }
        return edits
    }

    private func form(_ sheet: SheetScope) -> some View {
        let ready = problem == nil && !edits.isEmpty
        let save = {
            guard ready else { return }
            state.packs.edit(pack.pack, edits)
            sheet.close()
        }
        return SheetForm("Save", enabled: ready, error: problem, onAccept: save) {
            Field(text: $code, "Shortcode", keyboard: .url, onDone: save)
            Field(text: $words, "Description", onDone: save)
        }
    }

    @ViewBuilder private func rows(_ sheet: SheetScope) -> some View {
        MenuDivider()
        if pack.editable { MenuRow(Icons.image, "Replace image") { replacing = true } }
        MenuRow(Icons.copy, "Copy to", opens: true) { copying = true }
        if pack.editable {
            MenuRow(Icons.delete, "Delete", danger: true) {
                sheet.close {
                    state.show(
                        .confirm(
                            title: "Delete :\(entry.shortcode): for everyone?",
                            accept: "Delete",
                            hint: "This can't be undone.",
                            danger: true,
                            onAccept: { state.packs.edit(pack.pack, [.remove(value: [entry.shortcode])]) }
                        )
                    )
                }
            }
        }
    }
}

struct CopySheet: View {
    let state: AppState
    let from: PackRef
    let codes: [String]
    let move: Bool
    let onClosed: () -> Void

    var body: some View {
        let packs = (state.packs.library?.packs ?? []).filter { $0.editable && $0.pack != from }
        Sheet(title: move ? "Move to" : "Copy to", onClosed: onClosed) { sheet in
            if packs.isEmpty { Note("You can edit no other pack here.") }
            ForEach(packs, id: \.pack) { pack in
                ListRow(
                    packName(pack),
                    detail: audience(pack),
                    onClick: {
                        sheet.close {
                            state.client.emoji(
                                command: .copyEmoji(from: from, to: pack.pack, shortcodes: codes, keep: !move)
                            )
                        }
                    },
                    leading: { PackPicture(pack: pack) }
                )
            }
        }
        .task { if state.packs.library == nil { state.packs.load(nil) } }
    }
}
