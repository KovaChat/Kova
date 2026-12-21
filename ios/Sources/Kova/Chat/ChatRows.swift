import KovaCore
import SwiftUI

private let groupWindowMs: UInt64 = 300_000

enum Start { case day, group, same }

struct Run: Equatable {
    let head: String
    let summary: String
    let size: Int
}

struct DayRow: Equatable {
    var key: String
    let timestampMs: UInt64
    let label: String
}

struct TextRow: Equatable {
    let message: Message
    var key: String
    let time: String
    let text: PreparedText?
    let links: [PreviewLink]
    var start = Start.group
    var unreadStart = false
    var readByOthers = false
    var lastOwn = false
    var album: [TextRow] = []
}

struct ChangeRow: Equatable {
    var key: String
    let timestampMs: UInt64
    let icon: Icon
    let text: String
    let time: String
    let verb: Verb?
    let subject: String
    var run: Run?
}

enum ChatRow: Equatable {
    case day(DayRow)
    case text(TextRow)
    case change(ChangeRow)

    var key: String {
        switch self {
        case .day(let row): row.key
        case .text(let row): row.key
        case .change(let row): row.key
        }
    }

    var timestampMs: UInt64 {
        switch self {
        case .day(let row): row.timestampMs
        case .text(let row): row.message.timestampMs
        case .change(let row): row.timestampMs
        }
    }

    var text: TextRow? {
        if case .text(let row) = self { row } else { nil }
    }

    fileprivate func keyed(_ key: String) -> ChatRow {
        switch self {
        case .day(var row):
            row.key = key
            return .day(row)
        case .text(var row):
            row.key = key
            return .text(row)
        case .change(var row):
            row.key = key
            return .change(row)
        }
    }
}

struct Clock {
    let zone: TimeZone
    let clock24h: Bool

    private func formatter(_ pattern: String) -> DateFormatter {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = zone
        formatter.dateFormat = pattern
        return formatter
    }

    private func date(_ timestampMs: UInt64) -> Date {
        Date(timeIntervalSince1970: TimeInterval(timestampMs) / 1000)
    }

    func time(_ timestampMs: UInt64) -> String {
        formatter(clock24h ? "HH:mm" : "h:mm a").string(from: date(timestampMs))
    }

    func moment(_ timestampMs: UInt64) -> String {
        formatter("d MMM").string(from: date(timestampMs)) + " " + time(timestampMs)
    }

    func recent(_ timestampMs: UInt64) -> String {
        day(timestampMs) == "Today" ? time(timestampMs) : moment(timestampMs)
    }

    func day(_ timestampMs: UInt64, today: Date = Date()) -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone
        let shown = date(timestampMs)
        if calendar.isDate(shown, inSameDayAs: today) { return "Today" }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: today),
           calendar.isDate(shown, inSameDayAs: yesterday) {
            return "Yesterday"
        }
        let sameYear = calendar.component(.year, from: shown) == calendar.component(.year, from: today)
        return formatter(sameYear ? "d MMMM" : "d MMMM yyyy").string(from: shown)
    }
}

struct RowBuilder {
    let clock: Clock
    let preparer: TextPreparer
    var nicknames: [String: String] = [:]

    func build(_ item: TimelineItem) -> ChatRow? {
        switch item {
        case .dayDivider(let timestampMs):
            .day(DayRow(key: "day \(timestampMs)", timestampMs: timestampMs, label: clock.day(timestampMs)))
        case .message(let message): textRow(message)
        case .notice(let notice): changeRow(notice)
        case .hidden: nil
        }
    }

    private func textRow(_ message: Message) -> ChatRow {
        .text(
            TextRow(
                message: message,
                key: message.id.value,
                time: clock.time(message.timestampMs),
                text: richText(message.body).map(preparer.prepare),
                links: message.links
            )
        )
    }

    private func changeRow(_ notice: Notice) -> ChatRow {
        let shown = named(notice, nicknames)
        let sentence = noticeSentence(notice: shown)
        return .change(
            ChangeRow(
                key: "\(notice.timestampMs) \(notice.subjectId) \(sentence)",
                timestampMs: notice.timestampMs,
                icon: noticeIcon(notice.change),
                text: sentence,
                time: clock.time(notice.timestampMs),
                verb: noticeVerb(change: notice.change),
                subject: shown.subjectName
            )
        )
    }
}

func richText(_ body: MessageBody) -> RichText? {
    switch body {
    case .text(_, let rich): rich
    case .image(let value): value.caption
    case .video(let value): value.caption
    case .audio(let value): value.caption
    case .file(let value): value.caption
    case .gallery(let value): value.caption
    default: nil
    }
}

func arrange(_ rows: [ChatRow?], readUntilMs: UInt64?) -> [ChatRow] {
    let shown = rows.compactMap(\.self)
    let unread = readUntilMs.flatMap { firstUnread(shown, $0) }
    let lastOwn = shown.lastIndex { $0.text?.message.own == true }
    let lastRead = shown.lastIndex { $0.text?.message.readBy.isEmpty == false }
    var used: [String: Int] = [:]
    var arranged: [ChatRow] = []
    arranged.reserveCapacity(shown.count)
    for (index, row) in shown.enumerated() {
        let count = (used[row.key] ?? 0) + 1
        used[row.key] = count
        let keyed = row.keyed(count == 1 ? row.key : "\(row.key) #\(count)")
        guard case .text(var text) = keyed else {
            arranged.append(keyed)
            continue
        }
        text.start = start(shown, index, text, unread: index == unread)
        text.unreadStart = index == unread
        text.readByOthers = text.message.own && lastRead.map { index <= $0 } == true
        text.lastOwn = index == lastOwn && text.message.state == .sent
        arranged.append(.text(text))
    }
    return foldRuns(arranged)
}

struct Author {
    let id: String
    let atMs: UInt64

    func continues(_ above: Author?) -> Bool {
        guard let above, above.id == id else { return false }
        return atMs <= above.atMs || atMs - above.atMs <= groupWindowMs
    }
}

extension Author {
    init(_ message: Message) { self.init(id: message.senderId, atMs: message.timestampMs) }
}

private func start(_ rows: [ChatRow], _ index: Int, _ row: TextRow, unread: Bool) -> Start {
    let before = index > 0 ? rows[index - 1] : nil
    let message = row.message
    let above = before?.text.map { Author($0.message) }
    if !unread, message.reply == nil, Author(message).continues(above) { return .same }
    if case .day = before { return .day }
    return .group
}

private func firstUnread(_ rows: [ChatRow], _ readUntilMs: UInt64) -> Int? {
    var first: Int?
    for (index, row) in rows.enumerated() {
        guard let message = row.text?.message else { continue }
        if message.own || message.timestampMs <= readUntilMs {
            first = nil
        } else if first == nil {
            first = index
        }
    }
    return first
}

private func foldRuns(_ input: [ChatRow]) -> [ChatRow] {
    var rows = input
    var index = 0
    while index < rows.count {
        var end = index
        var changes: [ChangeRow] = []
        while end < rows.count, case .change(let change) = rows[end], change.verb != nil {
            changes.append(change)
            end += 1
        }
        if changes.count > 1, let last = changes.last {
            let text = summary(changes.compactMap { row in row.verb.map { (row.subject, $0) } })
            let run = Run(head: last.key, summary: text, size: changes.count)
            for (offset, var change) in changes.enumerated() {
                change.run = run
                rows[index + offset] = .change(change)
            }
        }
        index = max(end, index + 1)
    }
    return rows
}

func readersOf(_ rows: [ChatRow], _ id: String) -> [String] {
    guard let start = rows.firstIndex(where: { $0.text?.message.id.value == id }) else { return [] }
    var seen = Set<String>()
    return rows[start...].flatMap { $0.text?.message.readBy ?? [] }.filter { seen.insert($0).inserted }
}
