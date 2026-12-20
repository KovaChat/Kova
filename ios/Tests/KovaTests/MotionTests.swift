import Foundation
import KovaCore
import Testing
@testable import Kova

struct MotionTests {
    @Test func onlyAClearDragToTheLeftStartsAReply() {
        #expect(startsReply(CGPoint(x: -300, y: 0)))
        #expect(startsReply(CGPoint(x: -300, y: 170)))
        #expect(!startsReply(CGPoint(x: -300, y: 190)))
        #expect(!startsReply(CGPoint(x: -300, y: -190)))
        #expect(!startsReply(CGPoint(x: 300, y: 0)))
        #expect(!startsReply(.zero))
    }

    @Test func theMessageFollowsTheFingerThenResists() {
        #expect(swipeDistance(20) == 0)
        #expect(swipeDistance(-40) == 40)
        #expect(swipeDistance(-56) == 56)
        #expect(swipeDistance(-96) == 66)
        #expect(!swipeReplies(swipeDistance(-55)))
        #expect(swipeReplies(swipeDistance(-56)))
    }

    @Test func aJumpComesFromTheSideWhereTheChatWas() {
        let offsets: ClosedRange<CGFloat> = -8...1000
        #expect(jumpLead(from: 0, to: 600, within: offsets) == -70)
        #expect(jumpLead(from: 900, to: 600, within: offsets) == 70)
        #expect(jumpLead(from: 580, to: 600, within: offsets) == -20)
        #expect(jumpLead(from: -.infinity, to: 12, within: offsets) == -20)
        #expect(jumpLead(from: .infinity, to: -8, within: offsets) == 70)
    }

    @Test func onlyOwnNewMessagesMakeRoom() {
        let old = sampleRow("old")
        let mine = sampleRow("mine", own: true, state: .sending)
        #expect(rowsSent([mine, old], after: "old") == 1)
        #expect(rowsSent([sampleRow("other"), old], after: "old") == nil)
        #expect(rowsSent([sampleRow("echo", own: true), old], after: "old") == nil)
        #expect(rowsSent([mine], after: nil) == nil)
        #expect(rowsSent([mine], after: "gone") == nil)
    }

    @Test func thePictureKeepsItsShapeInTheViewer() {
        let area = CGSize(width: 400, height: 800)
        #expect(fitted(CGSize(width: 200, height: 100), in: area) == CGRect(x: 0, y: 300, width: 400, height: 200))
        #expect(fitted(CGSize(width: 100, height: 400), in: area) == CGRect(x: 100, y: 0, width: 200, height: 800))
        #expect(fitted(.zero, in: area) == CGRect(origin: .zero, size: area))
    }

    @Test func callTilesFillTheLastRow() {
        let frames = tileFrames(3, in: CGSize(width: 408, height: 408), gap: 8)
        #expect(frames == [
            CGRect(x: 0, y: 0, width: 200, height: 200),
            CGRect(x: 208, y: 0, width: 200, height: 200),
            CGRect(x: 0, y: 208, width: 408, height: 200),
        ])
    }

    @Test func animationsAreOnForSettingsSavedBeforeTheyExisted() throws {
        #expect(try JSONDecoder().decode(Choices.self, from: Data("{}".utf8)).animations)
        #expect(try !JSONDecoder().decode(Choices.self, from: Data(#"{"animations":false}"#.utf8)).animations)
    }
}

private func sampleRow(_ id: String, own: Bool = false, state: SendState = .sent) -> ChatRow {
    .text(
        TextRow(
            message: Message(
                id: MessageId(value: id, sent: state == .sent), senderId: "@a:localhost", senderName: "a", senderAvatar: nil, timestampMs: 0,
                body: .unsupported, edited: false, own: own, mentionsMe: false, state: state, failure: nil,
                uploadPercent: nil, warning: nil, editable: false, notice: false, forwarded: nil, reply: nil,
                reactions: [], thread: nil, readBy: [], link: nil, media: .none, album: nil
            ),
            key: id, time: "", text: nil, link: nil
        )
    )
}
