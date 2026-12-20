import SwiftUI
import UIKit

struct TypeStyle {
    enum Face: String {
        case plain = "IBMPlexSans"
        case italic = "IBMPlexSans-Italic"
        case medium = "IBMPlexSans-Medm"
        case semibold = "IBMPlexSans-SmBld"
        case mono = "IBMPlexMono"
        case icons = "KovaIcons"
    }

    static let naturalLine: CGFloat = 1.3

    var face = Face.plain
    var size: CGFloat = 16
    var relativeTo = Font.TextStyle.body
    var line: CGFloat = 1.4
    var color = Palette.text
    var underlined = false
    var tabular = false

    static let body = TypeStyle()
    static let label = TypeStyle(size: 14, relativeTo: .subheadline, color: Palette.textSecondary)
    static let heading = TypeStyle(
        face: .semibold, size: 14, relativeTo: .subheadline, color: Palette.textSecondary
    )
    static let small = TypeStyle(
        size: 12, relativeTo: .caption, color: Palette.muted, tabular: true
    )
    static let strong = TypeStyle(face: .semibold, color: Palette.textBright)
    static let title = TypeStyle(face: .semibold, size: 17, color: Palette.textBright)
    static let page = TypeStyle(
        face: .semibold, size: 24, relativeTo: .title2, line: 1.25, color: Palette.textBright
    )
    static let link = TypeStyle(size: 14, relativeTo: .subheadline, underlined: true)
    static let code = TypeStyle(face: .mono, size: 14, relativeTo: .subheadline)

    var font: Font {
        let font = Font.custom(face.rawValue, size: size, relativeTo: relativeTo)
        return tabular ? font.monospacedDigit() : font
    }

    var spacing: CGFloat { max(0, (line - Self.naturalLine) * size) }

    func with(face: Face? = nil, size: CGFloat? = nil, color: Color? = nil) -> TypeStyle {
        var style = self
        style.face = face ?? style.face
        style.size = size ?? style.size
        style.color = color ?? style.color
        return style
    }

    func uiFont(_ traits: UITraitCollection? = nil) -> UIFont {
        let font = UIFont(name: face.rawValue, size: size) ?? .systemFont(ofSize: size)
        return UIFontMetrics(forTextStyle: uiTextStyle).scaledFont(for: font, compatibleWith: traits)
    }

    private var uiTextStyle: UIFont.TextStyle {
        switch relativeTo {
        case .subheadline: .subheadline
        case .caption: .caption1
        case .title2: .title2
        default: .body
        }
    }
}
