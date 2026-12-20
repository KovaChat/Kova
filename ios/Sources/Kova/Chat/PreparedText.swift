import KovaCore
import SwiftUI

private let mentionPrefix = "https://matrix.to/#/@"
private let userPrefix = "https://matrix.to/#/"
private let cellBreak: Character = "\t"
private let readableChannel: UInt32 = 96
private let scriptScale: CGFloat = 0.75
let spoilerScheme = "kova-spoiler"

struct Passage: Equatable {
    let spans: [Span]
    let code: Block?
    let firstSecret: Int
    let nicknames: [String: String]

    func pieces(_ revealed: Set<Int>, size: CGFloat, folded: Bool) -> [Piece] {
        if let code, !spans.contains(where: { $0.style.spoiler || $0.emoticon != nil }) {
            return [.text(colored(code, size: size, folded: folded))]
        }
        var pieces: [Piece] = []
        var text = AttributedString()
        var secret = firstSecret - 1
        var open = false
        for span in spans {
            if span.style.spoiler && !open { secret += 1 }
            open = span.style.spoiler
            if open && !revealed.contains(secret) {
                var hidden = AttributedString(span.text)
                hidden.foregroundColor = Palette.selected
                hidden.backgroundColor = Palette.selected
                hidden.link = URL(string: "\(spoilerScheme):\(secret)")
                text += hidden
            } else if let emoticon = span.emoticon {
                if !text.characters.isEmpty { pieces.append(.text(text)) }
                text = AttributedString()
                pieces.append(.emoticon(emoticon, alt: span.text.isEmpty ? "emoji" : span.text))
            } else {
                text += styled(span, size: size)
            }
        }
        if !text.characters.isEmpty || pieces.isEmpty { pieces.append(.text(text)) }
        return pieces
    }

    private func colored(_ code: Block, size: CGFloat, folded: Bool) -> AttributedString {
        let all = plainText(code)
        let units = all.utf16
        let end = folded ? code.fold.map { Int($0.end) } ?? units.count : units.count
        var text = AttributedString()
        var place = 0
        var index = units.startIndex
        func add(to next: Int, _ color: Color?) {
            guard next > place else { return }
            let following = units.index(index, offsetBy: next - place)
            var part = AttributedString(all[index..<following])
            part.foregroundColor = color
            text += part
            (place, index) = (next, following)
        }
        for token in code.tokens where token.start < end {
            add(to: Int(token.start), nil)
            add(to: min(Int(token.end), end), Palette.code(token.kind))
        }
        add(to: end, nil)
        text.font = .custom(TypeStyle.Face.mono.rawValue, size: size, relativeTo: .body)
        return text
    }

    private func styled(_ span: Span, size: CGFloat) -> AttributedString {
        let user = mentionedUser(span)
        let style = span.style
        let words = user.map { "@\(nicknames[$0] ?? String(span.text.trimmingPrefix("@")))" } ?? span.text.withColorCross
        var text = AttributedString(words)
        let code = (style.code || style.math) && self.code == nil
        let small = style.superscript || style.subscript
        let face: TypeStyle.Face = code ? .mono
            : style.bold || user != nil ? .semibold
            : style.italic ? .italic
            : .plain
        let shownSize = small ? size * scriptScale : size
        text.font = .custom(face.rawValue, size: shownSize, relativeTo: .body)
        if style.superscript { text.baselineOffset = size * 0.35 }
        if style.subscript { text.baselineOffset = -size * 0.15 }
        let given = style.color.flatMap { style.background != nil || readable($0) ? $0 : nil }
        if user != nil {
            text.foregroundColor = Palette.textBright
        } else if let given {
            text.foregroundColor = Color(hex: given)
        }
        if let background = style.background {
            text.backgroundColor = Color(hex: background)
        } else if code || user != nil {
            text.backgroundColor = Palette.selected
        }
        if style.strike { text.strikethroughStyle = .single }
        if style.underline || (span.link != nil && user == nil) { text.underlineStyle = .single }
        if let link = span.link, let url = URL(string: link) { text.link = url }
        return text
    }
}

enum Piece {
    case text(AttributedString)
    case emoticon(MediaRef, alt: String)
}

struct TableLine: Equatable {
    let header: Bool
    let cells: [Passage]
}

enum TextPart: Equatable {
    case plain(Block, Passage)
    case table([TableLine])
}

struct Opened: Equatable {
    var secrets = Set<Int>()
    var blocks = Set<Int>()
}

struct PreparedText: Equatable {
    let parts: [TextPart]
    let jumbo: Bool
}

struct TextPreparer {
    var nicknames: [String: String] = [:]

    func prepare(_ rich: RichText) -> PreparedText {
        var parts: [TextPart] = []
        var table: [TableLine] = []
        var secrets = 0
        func passage(_ spans: [Span], code: Block?) -> Passage {
            let made = Passage(spans: spans, code: code, firstSecret: secrets, nicknames: nicknames)
            secrets += spoilers(spans)
            return made
        }
        func endTable() {
            if !table.isEmpty { parts.append(.table(table)) }
            table = []
        }
        for block in rich.blocks {
            switch block.kind {
            case .tableHeader, .tableRow:
                let cells = cells(block.spans).map { passage($0, code: nil) }
                table.append(TableLine(header: block.kind == .tableHeader, cells: cells))
            default:
                endTable()
                parts.append(.plain(block, passage(block.spans, code: block.kind == .code ? block : nil)))
            }
        }
        endTable()
        return PreparedText(parts: parts, jumbo: rich.jumbo)
    }
}

func plainText(_ rich: RichText) -> String {
    rich.blocks.map(plainText).joined(separator: "\n")
}

func plainText(_ block: Block) -> String { block.spans.map(\.text).joined() }

private func spoilers(_ spans: [Span]) -> Int {
    spans.indices.filter { spans[$0].style.spoiler && ($0 == 0 || !spans[$0 - 1].style.spoiler) }.count
}

private func cells(_ spans: [Span]) -> [[Span]] {
    var cells: [[Span]] = [[]]
    for span in spans {
        for (index, text) in span.text.split(separator: cellBreak, omittingEmptySubsequences: false).enumerated() {
            if index > 0 { cells.append([]) }
            if !text.isEmpty {
                var piece = span
                piece.text = String(text)
                cells[cells.count - 1].append(piece)
            }
        }
    }
    return cells
}

func mentionedUser(_ span: Span) -> String? {
    guard let link = span.link, link.hasPrefix(mentionPrefix) else { return nil }
    return String(link.dropFirst(userPrefix.count).prefix { $0 != "?" })
}

private func readable(_ color: UInt32) -> Bool {
    [color >> 16, color >> 8, color].contains { $0 & 0xff >= readableChannel }
}
