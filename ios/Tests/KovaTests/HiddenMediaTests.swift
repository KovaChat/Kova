import KovaCore
import Testing
@testable import Kova

private func row(_ media: MediaVisibility, sent: Bool = true, sticker: Bool = false) -> TextRow {
    let image = CoreImage(
        media: MediaRef(key: "mxc://x/y", encryption: nil, hidden: media == .hidden), name: "cat.png",
        width: nil, height: nil, size: nil, animated: false, blurhash: nil, caption: nil, sticker: sticker
    )
    let message = Message(
        id: MessageId(value: "1", sent: sent), senderId: "@a:x", senderName: "a", senderAvatar: nil, timestampMs: 0,
        body: .image(value: image), edited: false, own: false, mentionsMe: false, state: .sent, failure: nil,
        uploadPercent: nil, warning: nil, editable: false, notice: false, forwarded: nil, reply: nil,
        reactions: [], thread: nil, readBy: [], links: [], media: media, album: nil
    )
    return TextRow(message: message, key: "1", time: "", text: nil, links: [])
}

struct HiddenMediaTests {
    @Test func theMenuOffersTheOppositeOfWhatIsShown() {
        let offered = { (row: TextRow) in
            messageActions(row, MenuRights()).filter { $0 == .showMedia || $0 == .hideMedia }
        }
        #expect(offered(row(.hidden)) == [.showMedia])
        #expect(offered(row(.shown)) == [.hideMedia])
        #expect(offered(row(.none)).isEmpty)
        #expect(offered(row(.hidden, sent: false)).isEmpty)
    }

    @Test func theWordsNameWhatIsHidden() {
        #expect(MessageAction.showMedia.label(for: row(.hidden).message) == "Show picture")
        #expect(MessageAction.hideMedia.label(for: row(.shown, sticker: true).message) == "Hide sticker")
        #expect(MediaWords(.unsupported).show == "Show pictures")
    }

    @Test func aHiddenStickerIsNotOfferedForAPack() {
        #expect(customEmoji(row(.hidden, sticker: true).message).isEmpty)
        #expect(customEmoji(row(.shown, sticker: true).message).count == 1)
    }
}
