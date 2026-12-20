import KovaCore
import SwiftUI

private let cell: CGFloat = 56
private let shownSources = 6

struct CopySource {
    let emoji: Emoji
    let image: ExistingImage
}

func sourceOf(_ emoji: Emoji) -> CopySource {
    CopySource(
        emoji: emoji,
        image: ExistingImage(url: emoji.key, usage: .emoticon, body: nil, width: nil, height: nil, mimetype: nil)
    )
}

func sourceOf(_ sticker: Sticker) -> CopySource {
    CopySource(
        emoji: sticker.emoji,
        image: ExistingImage(
            url: sticker.emoji.key,
            usage: .sticker,
            body: sticker.body,
            width: sticker.width,
            height: sticker.height,
            mimetype: sticker.mimetype
        )
    )
}

func customEmoji(_ message: Message) -> [CopySource] {
    var found: [CopySource] = []
    switch message.body {
    case .image(let image) where image.sticker && !image.media.hidden:
        found.append(
            CopySource(
                emoji: Emoji(key: image.media.key, shortcode: shortcodeFromFileName(name: image.name), media: image.media),
                image: ExistingImage(
                    url: image.media.key,
                    usage: .sticker,
                    body: image.name,
                    width: image.width,
                    height: image.height,
                    mimetype: nil
                )
            )
        )
    case .text(_, let rich):
        for span in rich.blocks.flatMap(\.spans) {
            if let media = span.emoticon {
                let code = span.text.trimmingCharacters(in: [":"])
                found.append(sourceOf(Emoji(key: media.key, shortcode: code, media: media)))
            }
        }
    default: break
    }
    for reaction in message.reactions {
        if let media = reaction.media, !media.hidden { found.append(sourceOf(Emoji(key: media.key, shortcode: nil, media: media))) }
    }
    var seen = Set<String>()
    return found.filter { seen.insert($0.emoji.key).inserted }
}

func problemText(_ problem: ShortcodeProblem?, _ code: String) -> String? {
    switch problem {
    case nil: nil
    case .empty: "Give it a shortcode."
    case .invalid: "Use lowercase letters, digits, _, - and + only."
    case .taken: ":\(code): is already in this pack."
    }
}

private func codeOf(_ source: CopySource) -> String {
    let given = source.emoji.shortcode?.trimmingCharacters(in: [":"]).lowercased() ?? "emoji"
    return shortcodeProblem(code: given, taken: false) == nil ? given : shortcodeFromFileName(name: given)
}

struct CopyEmojiSheet: View {
    let state: AppState
    let sources: [CopySource]
    let onClosed: () -> Void
    @State private var chosen = 0
    @State private var code: String
    @State private var problem: String?

    init(state: AppState, sources: [CopySource], onClosed: @escaping () -> Void) {
        self.state = state
        self.sources = sources
        self.onClosed = onClosed
        _code = State(initialValue: sources.first.map(codeOf) ?? "")
    }

    var body: some View {
        if sources.indices.contains(chosen) {
            shown(sources[chosen])
        }
    }

    private func shown(_ source: CopySource) -> some View {
        Sheet(title: source.image.usage == .sticker ? "Copy this sticker to a pack" : "Copy this emoji to a pack", onClosed: onClosed) { sheet in
            if sources.count > 1 {
                HStack(spacing: 0) {
                    ForEach(Array(sources.prefix(shownSources).enumerated()), id: \.offset) { index, option in
                        EmojiCell(emoji: option.emoji, size: cell) {
                            chosen = index
                            code = codeOf(option)
                        }
                        .frame(width: cell, height: cell)
                    }
                }
            }
            if source.emoji.media?.encryption != nil {
                Note("This was sent encrypted. Everybody who sees a pack can open its images, so it can't go into one.")
            } else {
                form(source, sheet)
            }
        }
        .task { state.packs.load(nil) }
    }

    @ViewBuilder private func form(_ source: CopySource, _ sheet: SheetScope) -> some View {
        let packs = state.packs
        if source.image.usage == .emoticon {
            let favorite = state.emoji.isFavorite(source.emoji)
            MenuRow(
                favorite ? Icons.star : Icons.starOutline,
                favorite ? "Remove from favorites" : "Add to favorites"
            ) { sheet.close { state.emoji.setFavorite(source.emoji, !favorite) } }
        }
        Field(text: $code, "Shortcode", keyboard: .url)
        Note(problem ?? "Pick the pack it goes into.")
        SectionLabel("Packs")
        if packs.library == nil { Note("Loading emoji packs") }
        ForEach((packs.library?.packs ?? []).filter(\.editable), id: \.pack) { pack in
            let there = pack.entries.contains { $0.emoji.key == source.emoji.key }
            ListRow(
                packName(pack),
                detail: there ? "Already in this pack" : "\(pack.entries.count) emoji",
                enabled: !there,
                onClick: {
                    guard !there else { return }
                    let wanted = code.trimmed.trimmingCharacters(in: [":"])
                    let taken = pack.entries.contains { $0.shortcode == wanted }
                    problem = problemText(shortcodeProblem(code: wanted, taken: taken), wanted)
                    if problem == nil {
                        sheet.close {
                            packs.edit(pack.pack, [.addExisting(shortcode: wanted, image: source.image)])
                        }
                    }
                }
            )
        }
    }
}
