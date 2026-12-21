import KovaCore
import SwiftUI

private let inset: CGFloat = 6
private let shade = 0.6
private let markWidth: CGFloat = 2
private let widestCrop: CGFloat = 3

struct AlbumView: View {
    let head: TextRow
    let opened: [String: Opened]
    let histories: [String: EditHistory]
    let highlighted: String?
    let clock: Clock
    let showThread: Bool
    @Environment(\.chatActions) private var actions

    var body: some View {
        let hidden = head.album.filter { $0.message.media == .hidden }
        VStack(alignment: .leading, spacing: 0) {
            AlbumGrid(tiles: head.tiles, highlighted: highlighted)
            if !hidden.isEmpty {
                TextLink("Show all") { hidden.forEach { actions?.showMedia($0.message.id) } }
            }
            ForEach(albumCaptions(head.album), id: \.row.key) { number, row in
                HStack(alignment: .firstTextBaseline, spacing: inset) {
                    if let number { KovaText("\(number).", color: Palette.muted) }
                    VStack(alignment: .leading, spacing: 0) {
                        MessageText(row: row, opened: opened[row.key] ?? Opened())
                        LinkPreviewCards(row: row)
                    }
                }
                .padding(.top, albumGap)
                .partOfAlbum(row, actions)
            }
            ForEach(head.album, id: \.key) { row in
                let history = histories[row.message.id.value]
                VStack(alignment: .leading, spacing: 0) {
                    if let history { EditHistoryView(id: row.message.id.value, history: history) }
                    Footer(message: row.message, open: history != nil)
                }
                .partOfAlbum(row, actions)
            }
            if showThread {
                ForEach(head.album, id: \.key) { row in
                    if let thread = row.message.thread {
                        ThreadLine(thread: thread, message: row.message, clock: clock).partOfAlbum(row, actions)
                    }
                }
            }
        }
    }
}

struct GalleryView: View {
    let row: TextRow
    let gallery: Gallery
    @Environment(\.chatActions) private var actions

    var body: some View {
        let tiles = row.tiles
        VStack(alignment: .leading, spacing: 0) {
            if !tiles.isEmpty {
                AlbumGrid(tiles: tiles, highlighted: nil)
                if row.message.media == .hidden {
                    TextLink("Show all") { actions?.showMedia(row.message.id) }
                }
            }
            ForEach(Array(gallery.items.enumerated()), id: \.offset) { _, item in
                switch item {
                case .image, .video: EmptyView()
                case .audio(let audio): AudioCard(audio: audio)
                case .file(let file): FileCard(file: file)
                }
            }
        }
    }
}

private struct AlbumGrid: View {
    let tiles: [AlbumTile]
    let highlighted: String?
    @State private var spot = PictureSpot()
    @Environment(\.chatActions) private var actions

    var body: some View {
        let shown = tiles.prefix(mostTiles)
        let widest = albumPlaces(shown.count, width: widestPicture)
        AlbumLayout {
            ForEach(Array(shown.enumerated()), id: \.element.id) { index, tile in
                let last = index == mostTiles - 1
                TileView(
                    tile: tile,
                    number: index + 1,
                    count: tiles.count,
                    widest: widest[index].size,
                    more: last ? tiles.count - mostTiles : 0,
                    marked: (last ? tiles[index...] : tiles[index...index]).contains { $0.row.key == highlighted },
                    spot: spot,
                    onOpen: { open(tile) }
                )
            }
        }
        .clipShape(Shapes.small)
        .padding(.top, albumGap)
    }

    private func open(_ tile: AlbumTile) {
        let visible = tiles.filter { !$0.hidden }
        guard let at = visible.firstIndex(where: { $0.id == tile.id }) else { return }
        actions?.view(visible, at: at, spot)
    }
}

private struct AlbumLayout: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = min(proposal.width ?? widestPicture, widestPicture)
        return CGSize(width: width, height: albumPlaces(subviews.count, width: width).map(\.maxY).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (tile, place) in zip(subviews, albumPlaces(subviews.count, width: bounds.width)) {
            tile.place(
                at: CGPoint(x: bounds.minX + place.minX, y: bounds.minY + place.minY),
                proposal: ProposedViewSize(place.size)
            )
        }
    }
}

private struct TileView: View {
    let tile: AlbumTile
    let number: Int
    let count: Int
    let widest: CGSize
    let more: Int
    let marked: Bool
    let spot: PictureSpot
    let onOpen: () -> Void
    @Environment(\.chatActions) private var actions

    private var message: Message { tile.row.message }
    private var grouped: Bool { message.album != nil }

    private var show: String { "Show \(tile.slide.kind.lowercased())" }

    private var label: String {
        let caption = grouped ? plainOf(message) : ""
        return "\(tile.slide.kind) \(number) of \(count), \(caption.isEmpty ? tile.slide.name : caption)"
    }

    var body: some View {
        content
            .overlay {
                if more > 0 {
                    ZStack {
                        Palette.background.opacity(shade)
                        Line("+\(more)", style: .title, color: Palette.textBright)
                    }
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
                }
            }
            .overlay(alignment: .topLeading) {
                if message.state == .failed {
                    Glyph(Icons.alertCircle, color: Palette.error, label: "Couldn't send")
                        .background(Palette.background, in: Shapes.small)
                        .padding(inset)
                        .allowsHitTesting(false)
                }
            }
            .overlay(alignment: .bottomLeading) {
                if grouped, !message.reactions.isEmpty { Reactions(message: message).padding(inset) }
            }
            .overlay {
                Rectangle()
                    .strokeBorder(Palette.accent, lineWidth: markWidth)
                    .opacity(marked ? 1 : 0)
                    .animation(marked ? nil : Motion.fade(Motion.Time.markFade), value: marked)
                    .allowsHitTesting(false)
            }
            .clipped()
            .partOfAlbum(tile.row, actions)
    }

    @ViewBuilder private var content: some View {
        if tile.hidden {
            VStack(spacing: albumGap) {
                if more == 0 {
                    Glyph(icon, color: Palette.muted)
                    KovaText(show, style: .small, align: .center)
                }
            }
            .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
            .background(Palette.field)
            .contentShape(Rectangle())
            .messageTap(show) { actions?.showMedia(message.id) }
            .accessibilityLabel(label)
        } else {
            switch tile.slide {
            case .picture(let image):
                RemotePicture(
                    media: image.media, thumbnail: !image.animated, width: loadWidth, ratio: 1,
                    label: label, blurhash: image.blurhash, spot: spot, tile: true, onClick: onOpen
                )
            case .video(let video):
                VideoPoster(video: video, width: loadWidth, ratio: 1, label: label, tile: true, onClick: onOpen)
            }
        }
    }

    private var icon: Icon {
        switch tile.slide {
        case .picture: Icons.image
        case .video: Icons.video
        }
    }

    // A wide picture has to be loaded wider than its tile to fill the height.
    private var loadWidth: CGFloat {
        guard case (let width?, let height?) = tile.slide.size, width > 0, height > 0 else { return widest.width }
        let shape = min(CGFloat(width) / CGFloat(height), widestCrop)
        return max(widest.width, widest.height * shape)
    }
}

private extension View {
    func partOfAlbum(_ row: TextRow, _ actions: ChatActions?) -> some View {
        environment(\.messageMenu) { actions?.openMenu(row) }
            .background(ReplyMark(key: row.key))
    }
}
