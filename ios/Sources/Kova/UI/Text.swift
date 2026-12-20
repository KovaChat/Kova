import SwiftUI

private let cross = "\u{274c}"
private let colorCross = "\u{274c}\u{fe0f}"

extension String {
    var withColorCross: String {
        guard contains(cross) else { return self }
        return replacingOccurrences(of: colorCross, with: cross)
            .replacingOccurrences(of: cross, with: colorCross)
    }
}

extension View {
    func type(_ style: TypeStyle, color: Color? = nil) -> some View {
        font(style.font)
            .lineSpacing(style.spacing)
            .foregroundStyle(color ?? style.color)
            .underline(style.underlined)
    }
}

struct KovaText: View {
    let text: String
    var style = TypeStyle.body
    var color: Color?
    var align = TextAlignment.leading
    var lines: Int?

    init(
        _ text: String,
        style: TypeStyle = .body,
        color: Color? = nil,
        align: TextAlignment = .leading,
        lines: Int? = nil
    ) {
        self.text = text
        self.style = style
        self.color = color
        self.align = align
        self.lines = lines
    }

    var body: some View {
        Text(verbatim: text.withColorCross)
            .type(style, color: color)
            .multilineTextAlignment(align)
            .lineLimit(lines)
            .fixedSize(horizontal: false, vertical: lines == nil)
    }
}

struct Line: View {
    let text: String
    var style = TypeStyle.body
    var color: Color?

    init(_ text: String, style: TypeStyle = .body, color: Color? = nil) {
        self.text = text
        self.style = style
        self.color = color
    }

    var body: some View {
        KovaText(text, style: style, color: color, lines: 1)
    }
}

struct Glyph: View {
    let icon: Icon
    var size = Sizes.icon
    var color = Palette.textSecondary
    var label: String?

    init(
        _ icon: Icon,
        size: CGFloat = Sizes.icon,
        color: Color = Palette.textSecondary,
        label: String? = nil
    ) {
        self.icon = icon
        self.size = size
        self.color = color
        self.label = label
    }

    var body: some View {
        Text(verbatim: icon.glyph)
            .font(.custom(TypeStyle.Face.icons.rawValue, fixedSize: size))
            .foregroundStyle(color)
            .fixedSize()
            .frame(width: size, height: size)
            .accessibilityHidden(label == nil)
            .accessibilityLabel(label ?? "")
    }
}
