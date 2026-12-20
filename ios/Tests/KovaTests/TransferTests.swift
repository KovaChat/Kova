import KovaCore
import Testing
@testable import Kova

private func transfer(_ stage: TransferStage, incoming: Bool, id: String = "1", atMs: UInt64 = 0) -> Transfer {
    Transfer(
        id: id, userId: "@anna:localhost", name: "plan.pdf", size: 10, incoming: incoming, atMs: atMs, stage: stage
    )
}

private let me = "@me:localhost"
private let anna = "@anna:localhost"

private func text(_ sender: String, _ atMs: UInt64, _ album: AlbumPart? = nil) -> ChatRow {
    let message = Message(
        id: MessageId(value: "\(atMs)", sent: true), senderId: sender, senderName: "", senderAvatar: nil,
        timestampMs: atMs, body: .unsupported, edited: false, own: sender == me, mentionsMe: false, state: .sent,
        failure: nil, uploadPercent: nil, warning: nil, editable: false, notice: false, forwarded: nil, reply: nil,
        reactions: [], thread: nil, readBy: [], link: nil, media: .none, album: album
    )
    return .text(TextRow(message: message, key: "\(atMs)", time: "", text: nil, link: nil))
}

private func day(_ timestampMs: UInt64) -> ChatRow {
    .day(DayRow(key: "day \(timestampMs)", timestampMs: timestampMs, label: ""))
}

struct TransferTests {
    @Test func aCancelledTransferStaysOnlyWhenItHadStarted() {
        let cancelled = transfer(.cancelled, incoming: true)
        #expect(cancelled.stays(after: .running(done: 5)))
        #expect(cancelled.stays(after: .connecting))
        #expect(!cancelled.stays(after: .offered))
        #expect(!cancelled.stays(after: nil))
    }

    @Test func onlyTheSenderSeesAnExpiredOffer() {
        #expect(transfer(.expired, incoming: false).stays(after: .offered))
        #expect(!transfer(.expired, incoming: true).stays(after: .offered))
    }

    @Test func offersNameThePersonOrTheOtherDevice() {
        let status = { (incoming: Bool, person: String?) in
            transfer(.offered, incoming: incoming).status(person, done: 0, missing: false)
        }
        #expect(status(true, "Anna").hasSuffix(", sent directly"))
        #expect(status(false, "Anna").hasSuffix(", waiting for Anna"))
        #expect(status(false, nil).hasSuffix(", waiting for your other device"))
    }

    @Test func aTransferHangsBelowTheLastRowThatIsNotNewer() {
        let rows = [day(100), day(200), day(300)]
        let sent = [50, 200, 250, 900].map { transfer(.connecting, incoming: false, id: "\($0)", atMs: $0) }
        let placed = placeTransfers(sent, in: rows, own: me, reachedStart: true, atNewest: true)
        #expect(placed.first.map(\.transfer.id) == ["50"])
        #expect(placed.below.mapValues { $0.map(\.transfer.id) } == ["day 200": ["200", "250"], "day 300": ["900"]])
    }

    @Test func whoSentWhatStaysClearAroundACard() {
        let placed = { (rows: [ChatRow], cards: [(UInt64, incoming: Bool)]) in
            placeTransfers(
                cards.map { transfer(.connecting, incoming: $0.incoming, id: "\($0.0)", atMs: $0.0) },
                in: arrange(rows, readUntilMs: nil), own: me, reachedStart: true, atNewest: true
            )
        }
        let starts = { (placed: PlacedRows) in placed.rows.compactMap { $0.text?.start } }
        let joined = { (placed: PlacedRows) in placed.below.values.joined().map(\.joined) }

        let between = placed([text(me, 1), text(me, 3)], [(2, incoming: true)])
        #expect(starts(between) == [.group, .group] && joined(between) == [false])
        let same = placed([text(anna, 1), text(anna, 3)], [(2, incoming: true)])
        #expect(starts(same) == [.group, .same] && joined(same) == [true])
        let takesOver = placed([text(me, 1), text(anna, 4)], [(2, incoming: true), (3, incoming: true)])
        #expect(starts(takesOver) == [.group, .same] && joined(takesOver) == [false, true])
        let late = placed([text(anna, 1), text(anna, 900_000)], [(400_000, incoming: true)])
        #expect(starts(late) == [.group, .group] && joined(late) == [false])
        let underDay = placed([day(1), text(anna, 3)], [(2, incoming: true)])
        #expect(starts(underDay) == [.same] && joined(underDay) == [false])

        let album = placed(
            [text(me, 1, .first), text(me, 2, .middle), text(me, 4, .middle), text(me, 5, .last)], [(3, incoming: true)]
        )
        #expect(album.rows.map { $0.text?.album.count } == [2, 2] && starts(album) == [.group, .group])
        #expect(album.below.keys.sorted() == ["1"])
    }

    @Test func aTransferOutsideTheLoadedHistoryWaits() {
        let sent = [50, 900].map { transfer(.connecting, incoming: false, id: "\($0)", atMs: $0) }
        let placed = placeTransfers(sent, in: [day(100), day(200)], own: me, reachedStart: false, atNewest: false)
        #expect(placed.first.isEmpty && placed.below.isEmpty)
    }

    @Test func foldedChangesAreNoRowsUnlessOpenedOrHoldingACard() {
        let rows = ["a", "b", "c"].map { key in
            ChatRow.change(
                ChangeRow(
                    key: key, timestampMs: 1, icon: Icons.members, text: "", time: "", verb: nil, subject: "",
                    run: Run(head: "c", summary: "", size: 3)
                )
            )
        }
        var placed = PlacedRows(rows: rows)
        #expect(placed.folded(except: []).rows.map(\.key) == ["c"])
        #expect(placed.folded(except: ["c"]).rows.map(\.key) == ["a", "b", "c"])
        placed.below = ["a": [PlacedCard(transfer: transfer(.connecting, incoming: true), joined: false)]]
        #expect(placed.folded(except: []).rows.map(\.key) == ["a", "c"])
    }

    @Test func aReceivedFileNeverReplacesAnother() {
        let taken: Set<String> = ["plan.pdf", "plan 2.pdf", "notes"]
        #expect(freeName("plan.pdf", taken: taken.contains) == "plan 3.pdf")
        #expect(freeName("notes", taken: taken.contains) == "notes 2")
        #expect(freeName("new.pdf", taken: taken.contains) == "new.pdf")
    }

    @Test func volumesSavedBeforeTheSoundboardStillLoad() {
        #expect(readVolume("false 80 120") == PersonVolume(muted: false, voice: 80, stream: 120, soundboard: 100))
        let volume = PersonVolume(muted: true, voice: 80, stream: 120, soundboard: 30)
        #expect(readVolume(writtenVolume(volume)) == volume)
        #expect(readVolume("false 80 120 loud") == nil)
    }
}
