import CoreGraphics
import KovaCore

let albumGap: CGFloat = 4
let mostTiles = 5
private let rowShape: CGFloat = 0.75

enum AlbumMedia {
    case picture(CoreImage)
    case video(Video)

    init?(_ body: MessageBody) {
        switch body {
        case .image(let image): self = .picture(image)
        case .video(let video): self = .video(video)
        default: return nil
        }
    }

    init?(_ item: GalleryItem) {
        switch item {
        case .image(let image): self = .picture(image)
        case .video(let video): self = .video(video)
        case .audio, .file: return nil
        }
    }

    var kind: String {
        switch self {
        case .picture: "Picture"
        case .video: "Video"
        }
    }

    var name: String {
        switch self {
        case .picture(let image): image.name
        case .video(let video): video.name
        }
    }

    var media: MediaRef {
        switch self {
        case .picture(let image): image.media
        case .video(let video): video.media
        }
    }

    var size: (width: UInt32?, height: UInt32?) {
        switch self {
        case .picture(let image): (image.width, image.height)
        case .video(let video): (video.width, video.height)
        }
    }
}

struct AlbumTile: Identifiable {
    let id: String
    let slide: AlbumMedia
    let row: TextRow

    var hidden: Bool { row.message.media == .hidden }
}

extension TextRow {
    var parts: [TextRow] { album.isEmpty ? [self] : album }

    var tiles: [AlbumTile] {
        if case .gallery(let gallery) = message.body {
            return gallery.items.enumerated().compactMap { index, item in
                AlbumMedia(item).map { AlbumTile(id: "\(key) \(index)", slide: $0, row: self) }
            }
        }
        return album.compactMap { part in
            AlbumMedia(part.message.body).map { AlbumTile(id: part.key, slide: $0, row: part) }
        }
    }

    func holds(_ key: String) -> Bool { self.key == key || album.contains { $0.key == key } }
}

extension ChatRow {
    func holds(_ key: String) -> Bool { text?.holds(key) ?? (self.key == key) }
}

func foldAlbums(_ rows: [ChatRow]) -> [ChatRow] {
    var folded: [ChatRow] = []
    folded.reserveCapacity(rows.count)
    var index = 0
    while index < rows.count {
        let row = rows[index]
        index += 1
        guard case .text(var head) = row, let part = head.message.album, part != .last else {
            folded.append(row)
            continue
        }
        head.album = [head]
        var deleted: [ChatRow] = []
        while index < rows.count, case .text(let next) = rows[index] {
            if next.message.album == .middle || next.message.album == .last {
                head.album.append(next)
            } else if !replyable(next) {
                deleted.append(rows[index])
            } else {
                break
            }
            index += 1
            if next.message.album == .last { break }
        }
        if head.album.count == 1 { head.album = [] }
        folded.append(.text(head))
        folded += deleted
    }
    return folded
}

// The size only depends on the number of pictures, so nothing moves while they load.
func albumPlaces(_ count: Int, width: CGFloat) -> [CGRect] {
    func line(_ columns: Int, top: CGFloat = 0, height: CGFloat) -> [CGRect] {
        let wide = max((width - albumGap * CGFloat(columns - 1)) / CGFloat(columns), 0)
        return (0..<columns).map {
            CGRect(x: (wide + albumGap) * CGFloat($0), y: top, width: wide, height: height)
        }
    }
    let half = max((width - albumGap) / 2, 0)
    let third = max((width - 2 * albumGap) / 3, 0)
    switch count {
    case ...0: return []
    case 1: return line(1, height: width * rowShape)
    case 2: return line(2, height: half)
    case 3:
        let big = max((width - albumGap) * 2 / 3, 0)
        let small = CGSize(width: big / 2, height: max((big - albumGap) / 2, 0))
        return [
            CGRect(x: 0, y: 0, width: big, height: big),
            CGRect(origin: CGPoint(x: big + albumGap, y: 0), size: small),
            CGRect(origin: CGPoint(x: big + albumGap, y: small.height + albumGap), size: small),
        ]
    case 4:
        let height = half * rowShape
        return line(2, height: height) + line(2, top: height + albumGap, height: height)
    default:
        let height = half * rowShape
        return line(2, height: height) + line(3, top: height + albumGap, height: third)
    }
}

func albumCaptions(_ album: [TextRow]) -> [(number: Int?, row: TextRow)] {
    let captioned = album.enumerated().filter { $0.element.text != nil }
    return captioned.map { (captioned.count > 1 ? $0.offset + 1 : nil, $0.element) }
}

func nextSlide(_ at: Int, of count: Int, heading: CGFloat, width: CGFloat) -> Int {
    guard abs(heading) > width / 2 else { return at }
    return min(max(at + (heading < 0 ? 1 : -1), 0), count - 1)
}
