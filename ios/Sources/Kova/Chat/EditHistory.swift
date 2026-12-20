import KovaCore
import SwiftUI

private let firstShown = 3
private let onlyFormatting = "Only the formatting changed."
private let notAvailable = "Your homeserver has no earlier version of this message."

struct EditVersion: Equatable {
    let time: String
    let text: String
    let replaced: [Range<Int>]
}

struct EditHistory: Equatable {
    var versions: [EditVersion]?
    var note: String?
    var all = false

    static func built(_ revisions: [Revision], sentMs: UInt64, clock: Clock) -> EditHistory {
        let day = clock.day(sentMs)
        let versions = zip(revisions, revisions.dropFirst())
            .filter { $0.0.text != $0.1.text }
            .map { older, _ in
                EditVersion(
                    time: clock.day(older.timestampMs) == day ? clock.time(older.timestampMs) : clock.moment(older.timestampMs),
                    text: older.text,
                    replaced: older.replaced.map { Int($0.start)..<Int($0.end) }
                )
            }
        let note = revisions.count < 2 ? notAvailable : versions.isEmpty ? onlyFormatting : nil
        return EditHistory(versions: versions, note: note)
    }
}

extension ChatModel {
    func toggleEdits(_ id: MessageId) {
        if histories[id.value] != nil {
            histories[id.value] = nil
        } else {
            histories[id.value] = EditHistory()
            client.message(command: .loadEdits(value: id))
        }
    }

    func editsLoaded(_ id: MessageId, _ revisions: [Revision]) {
        guard var history = histories[id.value] else { return }
        let sent = main.message(id.value)?.message.timestampMs ?? revisions.first?.timestampMs ?? 0
        let all = history.all
        history = EditHistory.built(revisions, sentMs: sent, clock: builder.clock)
        history.all = all
        histories[id.value] = history
    }

    func editsFailed(_ id: MessageId) { histories[id.value] = nil }

    func showAllEdits(_ id: String) { histories[id]?.all = true }
}

struct EditHistoryView: View {
    let id: String
    let history: EditHistory
    @Environment(\.chatActions) private var actions

    var body: some View {
        VStack(alignment: .leading, spacing: lineGap) {
            if let note = history.note { KovaText(note, style: .label, color: Palette.muted) }
            if let versions = history.versions {
                let older = history.all ? 0 : max(versions.count - firstShown, 0)
                if older > 0 {
                    TextLink("Show \(older) older") {
                        actions?.chat.showAllEdits(id)
                    }
                }
                ForEach(Array(versions.dropFirst(older).enumerated()), id: \.offset) { _, version in
                    VersionLine(version: version)
                }
            } else {
                KovaText("Loading edits", style: .small)
            }
        }
        .padding(.bottom, lineGap)
    }
}

private struct VersionLine: View {
    let version: EditVersion

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
            Text(marked).type(.body, color: Palette.muted).fixedSize(horizontal: false, vertical: true)
            Line(version.time, style: .small, color: Palette.dim)
        }
        .accessibilityElement(children: .combine)
    }

    private var marked: AttributedString {
        var text = AttributedString(version.text)
        let utf8 = version.text.utf8
        for range in version.replaced {
            guard range.lowerBound >= 0, range.upperBound <= utf8.count, range.lowerBound < range.upperBound,
                  let start = String.Index(utf8.index(utf8.startIndex, offsetBy: range.lowerBound), within: version.text),
                  let end = String.Index(utf8.index(utf8.startIndex, offsetBy: range.upperBound), within: version.text),
                  let low = AttributedString.Index(start, within: text),
                  let high = AttributedString.Index(end, within: text)
            else { continue }
            text[low..<high].foregroundColor = Palette.error
            text[low..<high].strikethroughStyle = .single
        }
        return text
    }
}
