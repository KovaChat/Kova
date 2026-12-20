import CoreGraphics
import KovaCore
import Testing
@testable import Kova

private func image(_ name: String) -> CoreImage {
    CoreImage(
        media: MediaRef(key: name, encryption: nil, hidden: false), name: name, width: nil, height: nil, size: nil,
        animated: false, blurhash: nil, caption: nil, sticker: false
    )
}

private func row(_ key: String, _ album: AlbumPart?, body: MessageBody? = nil, caption: String? = nil) -> ChatRow {
    let message = Message(
        id: MessageId(value: key, sent: true), senderId: "@a:x", senderName: "a", senderAvatar: nil, timestampMs: 0,
        body: body ?? .image(value: image(key)), edited: false, own: false, mentionsMe: false, state: .sent,
        failure: nil, uploadPercent: nil, warning: nil, editable: false, notice: false, forwarded: nil, reply: nil,
        reactions: [], thread: nil, readBy: [], link: nil, media: .none, album: album
    )
    let rich = caption.map { _ in RichText(blocks: [], jumbo: false) }
    return .text(
        TextRow(message: message, key: key, time: "", text: rich.map(TextPreparer().prepare), link: nil)
    )
}

private let deleted = MessageBody.redacted(value: Deletion(by: nil, reason: nil))

private func shape(_ rows: [ChatRow]) -> [String] {
    foldAlbums(rows).map { row in
        let album = row.text?.album.map(\.key) ?? []
        return album.isEmpty ? row.key : album.joined(separator: "+")
    }
}

struct AlbumTests {
    @Test func neighborsBecomeOneRowAndKeepTheirOrder() {
        #expect(shape([row("a", nil), row("b", .first), row("c", .middle), row("d", .last), row("e", nil)])
            == ["a", "b+c+d", "e"])
        #expect(shape([row("a", .first), row("b", .last), row("c", .first), row("d", .last)]) == ["a+b", "c+d"])
    }

    @Test func aDeletedPictureInTheMiddleMovesBelowTheAlbum() {
        #expect(shape([row("a", .first), row("x", nil, body: deleted), row("b", .last), row("y", nil, body: deleted)])
            == ["a+b", "x", "y"])
    }

    @Test func noRowIsLostWhenTheAlbumHasNoEnd() {
        #expect(shape([row("a", .middle), row("b", .first), row("c", nil)]) == ["a", "b", "c"])
    }

    @Test func aRowHoldsEveryPictureOfItsAlbumAndChangesWithIt() {
        let two = foldAlbums([row("a", .first), row("b", .last)])
        let three = foldAlbums([row("a", .first), row("b", .middle), row("c", .last)])
        #expect(two[0].holds("b") && !two[0].holds("c"))
        #expect(two[0].key == three[0].key && two[0] != three[0])
    }

    @Test(arguments: [243.0, 400.0]) func tilesFillTheWidthWithoutOverlapping(width: Double) {
        for count in 1...7 {
            let places = albumPlaces(count, width: width)
            #expect(places.count == min(count, mostTiles))
            #expect(abs((places.map(\.maxX).max() ?? 0) - width) < 0.01)
            for (index, one) in places.enumerated() {
                for other in places[(index + 1)...] { #expect(!one.intersects(other)) }
            }
        }
    }

    @Test func onlySeveralCaptionsAreNumbered() {
        let numbers = { (rows: [ChatRow]) in albumCaptions(rows.compactMap(\.text)).map(\.number) }
        #expect(numbers([row("a", .first), row("b", .last, caption: "x")]) == [nil])
        #expect(numbers([row("a", .first, caption: "x"), row("b", .middle), row("c", .last, caption: "y")]) == [1, 3])
    }

    @Test func aGalleryShowsItsPicturesAsTiles() {
        let file = File(media: MediaRef(key: "f", encryption: nil, hidden: false), name: "f", size: nil, caption: nil)
        let gallery = Gallery(items: [.file(value: file), .image(value: image("p"))], caption: nil)
        let message = row("g", nil, body: .gallery(value: gallery)).text
        #expect(message?.tiles.map(\.id) == ["g 1"])
        #expect(message.map { previewText($0.message) } == "Sent an album")
    }

    @Test func aSwipeGoesOneSlideAndStopsAtTheEnds() {
        #expect(nextSlide(0, of: 3, heading: -300, width: 400) == 1)
        #expect(nextSlide(0, of: 3, heading: -100, width: 400) == 0)
        #expect(nextSlide(0, of: 3, heading: 300, width: 400) == 0)
        #expect(nextSlide(2, of: 3, heading: -300, width: 400) == 2)
    }
}
