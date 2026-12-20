import KovaCore
import SwiftUI

private let height: CGFloat = 0.78
private let shortHeight: CGFloat = 1
private let shortWindow: CGFloat = 480
private let tones: UInt8 = 6

enum PickerTab: CaseIterable {
    case emoji, gifs, stickers

    var label: String {
        switch self {
        case .emoji: "Emoji"
        case .gifs: "GIFs"
        case .stickers: "Stickers"
        }
    }

    var hint: String {
        switch self {
        case .emoji: "Search emoji"
        case .gifs: "Search GIFs"
        case .stickers: "Search stickers"
        }
    }
}

struct PickerTarget {
    let emoji: (Emoji) -> Void
    let gif: ((Gif, GifView) -> Void)?
    let sticker: ((Sticker) -> Void)?
    let onRemove: (() -> Void)?

    init(
        emoji: @escaping (Emoji) -> Void,
        onRemove: (() -> Void)? = nil,
        gif: ((Gif, GifView) -> Void)? = nil,
        sticker: ((Sticker) -> Void)? = nil
    ) {
        self.emoji = emoji
        self.onRemove = onRemove
        self.gif = gif
        self.sticker = sticker
    }
}

struct PickerSheet: View {
    let state: AppState
    let target: PickerTarget
    let onClosed: () -> Void
    @State private var tab = PickerTab.emoji
    @State private var gifView = GifView.favorites
    @State private var toning = false
    @State private var held: Emoji?
    @State private var heldGif: Gif?
    @State private var tagged: Gif?
    @State private var search = ""

    var body: some View {
        Sheet(
            title: tagged == nil ? nil : "Tags",
            scrolls: false,
            onBack: tagged == nil ? nil : { tagged = nil },
            onClosed: onClosed
        ) { sheet in
            ZStack(alignment: .top) {
                choices(sheet)
                    .opacity(tagged == nil ? 1 : 0)
                    .allowsHitTesting(tagged == nil)
                    .accessibilityHidden(tagged != nil)
                if let tagged { ScrollView { TagRows(model: state.gifs, gif: tagged) } }
            }
            .containerRelativeFrame(.vertical) { length, _ in
                length * (length < shortWindow ? shortHeight : height)
            }
        }
        .task { state.emoji.ensurePacks() }
    }

    private var tabs: [PickerTab] {
        PickerTab.allCases.filter { tab in
            switch tab {
            case .emoji: true
            case .gifs: target.gif != nil
            case .stickers: target.sticker != nil
            }
        }
    }

    private func choices(_ sheet: SheetScope) -> some View {
        VStack(spacing: Sizes.gap / 2) {
            if tabs.count > 1 {
                ChoiceBar(labels: tabs.map(\.label), selected: tabs.firstIndex(of: tab) ?? 0) {
                    tab = tabs[$0]
                    held = nil
                    heldGif = nil
                }
            }
            if let remove = target.onRemove {
                MenuRow(Icons.delete, "Remove the emoji") { sheet.close(then: remove) }
            }
            HStack(spacing: 0) {
                Field(text: $search, tab == .gifs ? gifView.hint : tab.hint, keyboard: .search, icon: Icons.search)
                if tab == .emoji {
                    IconButton(Icons.account, "Skin tone", selected: toning) { toning.toggle() }
                }
            }
            if toning && tab == .emoji {
                ToneRow { tone in
                    state.emoji.setTone(tone)
                    toning = false
                }
            }
            if let held { EmojiActions(state: state, emoji: held, sheet: sheet) { self.held = nil } }
            if let gif = heldGif {
                GifActions(model: state.gifs, gif: gif, onTag: {
                    tagged = gif
                    heldGif = nil
                }) { heldGif = nil }
            }
            content(sheet).frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    @ViewBuilder
    private func content(_ sheet: SheetScope) -> some View {
        switch tab {
        case .emoji:
            EmojiGrid(
                model: state.emoji,
                query: search,
                onPick: { picked in
                    state.emoji.used(picked)
                    sheet.close { target.emoji(picked) }
                },
                onLongPick: { held = $0 }
            )
        case .gifs:
            GifGrid(
                model: state.gifs,
                view: gifView,
                onView: { gifView = $0 },
                query: search,
                onQuery: { search = $0 },
                onPick: { gif in
                    let view = gifView
                    sheet.close { target.gif?(gif, view) }
                },
                onLongPick: { heldGif = $0 }
            )
        case .stickers:
            StickerGrid(
                model: state.emoji,
                query: search,
                onPick: { sticker in sheet.close { target.sticker?(sticker) } },
                onLongPick: { held = $0.emoji }
            )
        }
    }
}

private struct ToneRow: View {
    let onPick: (UInt8) -> Void

    var body: some View {
        HStack(spacing: 0) {
            ForEach(0..<tones, id: \.self) { tone in
                EmojiCell(emoji: toneSample(tone: tone), size: Sizes.avatarList) { onPick(tone) }
            }
        }
    }
}

private struct EmojiActions: View {
    let state: AppState
    let emoji: Emoji
    let sheet: SheetScope
    let onDone: () -> Void

    var body: some View {
        let model = state.emoji
        let favorite = model.isFavorite(emoji)
        HStack(spacing: Sizes.gap) {
            if let media = emoji.media {
                Emoticon(media: media, alt: emoji.shortcode ?? "emoji", size: Sizes.avatarList)
            } else {
                KovaText(emoji.key, style: .title)
            }
            Line(emoji.shortcode.map { ":\($0.trimmingCharacters(in: [":"])):" } ?? "")
                .frame(maxWidth: .infinity, alignment: .leading)
            IconButton(
                favorite ? Icons.star : Icons.starOutline,
                favorite ? "Remove from favorites" : "Add to favorites"
            ) { model.setFavorite(emoji, !favorite) }
            if emoji.media != nil {
                IconButton(Icons.imagePlus, "Copy to pack") {
                    sheet.close {
                        let source = model.sticker(emoji.key).map(sourceOf) ?? sourceOf(emoji)
                        state.show(.copyEmoji([source]))
                    }
                }
            }
            IconButton(Icons.close, "Close", onClick: onDone)
        }
        .padding(.leading, Sizes.fieldPadding)
        .background(Palette.field, in: Shapes.small)
    }
}

private struct GifActions: View {
    let model: GifModel
    let gif: Gif
    let onTag: () -> Void
    let onDone: () -> Void

    var body: some View {
        let favorite = model.isFavorite(gif.url)
        HStack(spacing: 0) {
            MenuRow(
                favorite ? Icons.star : Icons.starOutline,
                favorite ? "Remove from favorites" : "Add to favorites"
            ) { model.setFavorite(gif, !favorite) }
            if favorite { IconButton(Icons.flag, "Tags", onClick: onTag) }
            IconButton(Icons.close, "Close", onClick: onDone)
        }
        .background(Palette.field, in: Shapes.small)
    }
}
