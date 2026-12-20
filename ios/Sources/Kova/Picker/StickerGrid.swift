import KovaCore
import SwiftUI

private let cellSize: CGFloat = 88

struct StickerGrid: View {
    let model: EmojiModel
    let query: String
    let onPick: (Sticker) -> Void
    let onLongPick: (Sticker) -> Void

    var body: some View {
        let packs = model.packs
        let wanted = query.trimmed
        let shown = (packs?.stickers ?? []).compactMap { pack -> StickerPack? in
            let kept = pack.stickers.filter { sticker in
                wanted.isEmpty
                    || sticker.body.localizedCaseInsensitiveContains(wanted)
                    || (sticker.emoji.shortcode ?? "").localizedCaseInsensitiveContains(wanted)
            }
            guard !kept.isEmpty else { return nil }
            var copy = pack
            copy.stickers = kept
            return copy
        }
        if shown.isEmpty {
            Note(
                packs == nil ? "Loading"
                    : packs?.stickers.isEmpty == true ? "No sticker packs yet. Add one in Settings, under Emoji."
                    : "No stickers match."
            )
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else {
            ScrollView {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: cellSize), spacing: 0)], spacing: 0) {
                    ForEach(shown, id: \.id) { pack in
                        SwiftUI.Section {
                            ForEach(pack.stickers, id: \.emoji.key) { sticker in
                                cell(sticker)
                            }
                        } header: {
                            SectionLabel(pack.name ?? "Your stickers")
                        }
                    }
                }
            }
        }
    }

    private func cell(_ sticker: Sticker) -> some View {
        ZStack {
            if let media = sticker.emoji.media {
                Emoticon(media: media, alt: sticker.body, size: cellSize)
            }
        }
        .padding(Sizes.gap)
        .frame(maxWidth: .infinity)
        .aspectRatio(1, contentMode: .fit)
        .contentShape(Rectangle())
        .pressable(onLongPress: { onLongPick(sticker) }, action: { onPick(sticker) })
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(sticker.body)
        .accessibilityAddTraits(.isButton)
    }
}
