import KovaCore
import SwiftUI

extension Color {
    init(hex: UInt32, opacity: Double = 1) {
        self.init(
            .sRGB,
            red: Double(hex >> 16 & 0xff) / 255,
            green: Double(hex >> 8 & 0xff) / 255,
            blue: Double(hex & 0xff) / 255,
            opacity: opacity
        )
    }
}

enum Palette {
    static let background = Color(hex: 0x000000)
    static let surface = Color(hex: 0x0a0a0a)
    static let field = Color(hex: 0x121212)
    static let selected = Color(hex: 0x242424)
    static let line = Color(hex: 0x1c1c1c)
    static let popoverLine = Color(hex: 0x2a2a2a)
    static let dim = Color(hex: 0x4d4d4d)
    static let muted = Color(hex: 0x6e6e6e)
    static let textSecondary = Color(hex: 0x9a9a9a)
    static let text = Color(hex: 0xdcdcdc)
    static let textBright = Color(hex: 0xe6e6e6)
    static let accent = Color(hex: 0x5a7aa8)
    static let accentField = Color(hex: 0x1f2a3a)
    static let onAccent = Color(hex: 0x000000)
    static let error = Color(hex: 0xa35d71)
    static let live = Color(hex: 0x6f986c)
    static let idle = Color(hex: 0xa79775)
    static let selection = Color(hex: 0x5a7aa8, opacity: 0.38)
    static let scrim = Color(hex: 0x000000, opacity: 0.7)
    private static let senders: [UInt32] = [
        0x5a7aa8, 0x797faa, 0x63978f, 0x6f986c, 0xa79775, 0xa8785a, 0x886fa5, 0xa4829b,
    ]

    static func code(_ kind: TokenKind) -> Color {
        switch kind {
        case .keyword: Color(hex: senders[1])
        case .type: Color(hex: senders[2])
        case .function: accent
        case .number: idle
        case .comment: muted
        case .string, .added: live
        case .removed: error
        }
    }

    static func sender(_ userId: String) -> Color {
        let hash = userId.utf8.reduce(UInt32(0)) { $0 &* 31 &+ UInt32($1) }
        return Color(hex: senders[Int(hash % UInt32(senders.count))])
    }
}
