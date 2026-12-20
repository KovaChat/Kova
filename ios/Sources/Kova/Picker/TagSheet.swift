import KovaCore
import SwiftUI

struct TagRows: View {
    let model: GifModel
    let gif: Gif
    @State private var input = ""

    var body: some View {
        let library = model.library
        let names = library?.tags() ?? []
        let chosen = Set((library?.favorite(url: gif.url)?.tags ?? []).compactMap { tag in
            Int(tag) < names.count ? names[Int(tag)] : nil
        })
        let typed = input.trimmed
        VStack(alignment: .leading, spacing: 0) {
            Field(text: $input, "Find or create a tag", onDone: { create(names) }) {
                KovaButton("Add") { create(names) }
            }
            if names.isEmpty {
                Note("No tags yet. Type a name to make the first one.")
            }
            ForEach(names.filter { typed.isEmpty || $0.localizedCaseInsensitiveContains(typed) }, id: \.self) { name in
                CheckRow(name, checked: chosen.contains(name)) { on in
                    model.command(.setTag(tag: name, gifs: [gif], enabled: on))
                }
            }
        }
    }

    private func create(_ names: [String]) {
        let typed = input.trimmed
        guard !typed.isEmpty else { return }
        if let known = names.first(where: { $0.caseInsensitiveCompare(typed) == .orderedSame }) {
            model.command(.setTag(tag: known, gifs: [gif], enabled: true))
        } else {
            model.command(.createTag(name: typed, gifs: [gif]))
        }
        input = ""
    }
}

struct TagGroup: View {
    let state: AppState

    var body: some View {
        if let library = state.gifs.library {
            let names = library.tags()
            let counts = library.tagCounts()
            SettingsGroup("Tags") {
                if names.isEmpty {
                    Note("No tags yet. Hold a GIF in the picker to tag it.")
                } else {
                    Note("A hidden tag keeps its GIFs out of your favorites until you pick that tag.")
                    ForEach(Array(names.enumerated()), id: \.offset) { index, name in
                        let hidden = library.isHidden(tag: UInt16(clamping: index))
                        let count = index < counts.tagged.count ? Int(counts.tagged[index]) : 0
                        ListRow(
                            name,
                            detail: count == 1 ? "1 GIF" : "\(count) GIFs",
                            color: hidden ? Palette.muted : Palette.text,
                            trailing: { actions(name, hidden: hidden) }
                        )
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func actions(_ name: String, hidden: Bool) -> some View {
        IconButton(hidden ? Icons.eyeOff : Icons.eye, hidden ? "Show \(name)" : "Hide \(name)") {
            state.client.gifs(command: .setTagHidden(tag: name, hidden: !hidden))
        }
        IconButton(Icons.edit, "Rename \(name)") {
            state.show(
                .asked(
                    AskedForm(
                        title: "Rename the tag",
                        hint: "Its GIFs keep it under the new name.",
                        accept: "Save",
                        inputs: [FormInput(label: "Tag name", given: name)]
                    ) { values, _ in state.client.gifs(command: .renameTag(tag: name, name: values[0])) }
                )
            )
        }
        IconButton(Icons.delete, "Delete \(name)") {
            state.show(
                .confirm(
                    title: "Delete the tag \(name)?",
                    accept: "Delete",
                    hint: "The GIFs stay in your favorites.",
                    danger: true,
                    onAccept: { state.client.gifs(command: .deleteTag(value: name)) }
                )
            )
        }
    }
}
