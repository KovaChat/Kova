import KovaCore
import SwiftUI

private let columnWidth: CGFloat = 150
private let loadAhead = 8
private let searchDelay = Duration.milliseconds(250)
private let tallest: CGFloat = 0.5
private let widest: CGFloat = 3

private struct Wanted: Equatable {
    let view: GifView
    let query: String
    let tag: String?
    let library: ObjectIdentifier?
    let found: [Gif]
}

struct GifGrid: View {
    let model: GifModel
    let view: GifView
    let onView: (GifView) -> Void
    let query: String
    let onQuery: (String) -> Void
    let onPick: (Gif) -> Void
    let onLongPick: (Gif) -> Void
    @State private var tag: String?
    @State private var gifs: [Gif] = []

    var body: some View {
        let names = model.library?.tags() ?? []
        VStack(spacing: Sizes.gap / 2) {
            ChoiceBar(labels: GifView.allCases.map(\.label), selected: GifView.allCases.firstIndex(of: view) ?? 0) {
                onView(GifView.allCases[$0])
            }
            if view == .search {
                let words = query.trimmed.isEmpty
                    ? model.categories.map { ($0.name, $0.query) }
                    : model.suggestions.map { ($0, $0) }
                Chips(names: words.map(\.0), chosen: nil) { name in
                    if let word = words.first(where: { $0.0 == name }) { onQuery(word.1) }
                }
            } else {
                Chips(names: names, chosen: tag) { tag = $0 == tag ? nil : $0 }
            }
            if !gifs.isEmpty {
                Tiles(model: model, view: view, gifs: gifs, onPick: onPick, onLongPick: onLongPick)
            } else if model.loading && view == .search {
                Spinner().frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                Note(emptyText).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
        }
        .task(id: view == .search ? query : nil) {
            guard view == .search else { return }
            if !query.trimmed.isEmpty { try? await Task.sleep(for: searchDelay) }
            if !Task.isCancelled { model.search(query) }
        }
        .task(id: Wanted(
            view: view,
            query: query,
            tag: tag,
            library: model.library.map(ObjectIdentifier.init),
            found: model.found
        )) {
            let chosen = tag.flatMap { names.firstIndex(of: $0) }.map { UInt16(clamping: $0) }
            gifs = model.shown(view, query, chosen)
        }
    }

    private var emptyText: String {
        if view == .search { return model.error ?? "No GIFs found." }
        if !query.trimmed.isEmpty { return "No GIFs match." }
        if view == .favorites { return "No favorite GIFs yet. Hold a GIF here or in a chat to add it." }
        return "GIFs you send show up here."
    }
}

private struct Chips: View {
    let names: [String]
    let chosen: String?
    let onClick: (String) -> Void

    var body: some View {
        if !names.isEmpty {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: Sizes.gap / 2) {
                    ForEach(names, id: \.self) { name in
                        let on = name == chosen
                        Line(name, style: .label, color: on ? Palette.textBright : Palette.textSecondary)
                            .padding(.horizontal, Sizes.fieldPadding)
                            .frame(minHeight: Sizes.row)
                            .background(on ? Palette.selected : Palette.field, in: Shapes.small)
                            .pressable { onClick(name) }
                            .accessibilityAddTraits(on ? .isSelected : [])
                    }
                }
            }
        }
    }
}

private struct Tiles: View {
    let model: GifModel
    let view: GifView
    let gifs: [Gif]
    let onPick: (Gif) -> Void
    let onLongPick: (Gif) -> Void
    var body: some View {
        GeometryReader { proxy in
            tiles(proxy.size.width)
        }
    }

    private func tiles(_ width: CGFloat) -> some View {
        let count = max(1, Int(width / columnWidth))
        let spacing = Sizes.gap / 2
        let tile = max((width - spacing * CGFloat(count - 1)) / CGFloat(count), 1)
        return ScrollView {
            HStack(alignment: .top, spacing: spacing) {
                ForEach(columns(count), id: \.self) { column in
                    LazyVStack(spacing: spacing) {
                        ForEach(column, id: \.self) { index in
                            GifTile(model: model, gif: gifs[index], width: tile) {
                                onPick(gifs[index])
                            } onLongClick: {
                                onLongPick(gifs[index])
                            }
                            .task(id: gifs.count) {
                                if view == .search, index >= gifs.count - loadAhead { model.loadMore() }
                            }
                        }
                    }
                    .frame(width: tile)
                }
            }
        }
    }

    private func columns(_ count: Int) -> [[Int]] {
        var columns = Array(repeating: [Int](), count: count)
        var heights = Array(repeating: CGFloat(0), count: count)
        for (index, gif) in gifs.enumerated() {
            let shortest = heights.indices.min { heights[$0] < heights[$1] } ?? 0
            columns[shortest].append(index)
            heights[shortest] += 1 / ratio(gif)
        }
        return columns
    }
}

private func ratio(_ gif: Gif) -> CGFloat {
    let known = gif.width > 0 && gif.height > 0
    let ratio = known ? CGFloat(gif.width) / CGFloat(gif.height) : 1
    return min(max(ratio, tallest), widest)
}

private struct GifTile: View {
    let model: GifModel
    let gif: Gif
    let width: CGFloat
    let onClick: () -> Void
    let onLongClick: () -> Void
    @Environment(\.displayScale) private var scale
    @Environment(\.preferences) private var preferences

    var body: some View {
        let animated = preferences?.now.animateGifs != false
        let media = MediaRef(key: gif.src, encryption: nil, hidden: false)
        Palette.field
            .frame(width: width, height: width / ratio(gif))
            .overlay {
                Loaded(store: model.previews, media: media, variant: false, width: Int(width * scale)) { slot in
                    if let picture = slot.picture {
                        PictureView(picture: picture, animated: animated)
                    } else if slot.failed {
                        Glyph(Icons.image)
                    }
                }
            }
            .overlay(alignment: .topTrailing) {
                if model.isFavorite(gif.url) {
                    Glyph(Icons.star, size: Sizes.avatarSmall, color: Palette.textBright, label: "Favorite")
                        .padding(Sizes.gap / 2)
                }
            }
            .clipShape(Shapes.small)
            .pressable(onLongPress: onLongClick, action: onClick)
            .accessibilityLabel("GIF")
            .accessibilityHint("Send")
            .accessibilityAction(named: "GIF menu", onLongClick)
    }
}
