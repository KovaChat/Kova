import SwiftUI

let disabledOpacity = 0.4
private let minimumWidth: CGFloat = 72

enum ButtonKind {
    case primary, plain, danger, quiet

    var background: Color {
        switch self {
        case .primary: Palette.accent
        case .plain, .danger: Palette.selected
        case .quiet: .clear
        }
    }

    var text: Color {
        switch self {
        case .primary: Palette.onAccent
        case .plain, .quiet: Palette.text
        case .danger: Palette.error
        }
    }
}

struct PressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? Palette.selected : .clear, in: Shapes.small)
            .contentShape(Rectangle())
    }
}

extension View {
    func pressable(
        enabled: Bool = true,
        onLongPress: (() -> Void)? = nil,
        action: @escaping () -> Void
    ) -> some View {
        Pressable(enabled: enabled, onLongPress: onLongPress, action: action) { self }
    }
}

private struct Pressable<Content: View>: View {
    let enabled: Bool
    let onLongPress: (() -> Void)?
    let action: () -> Void
    @ViewBuilder let content: () -> Content
    @State private var held = false

    var body: some View {
        if let onLongPress {
            Button {
                if held { held = false } else { action() }
            } label: { content() }
                .buttonStyle(PressStyle())
                .disabled(!enabled)
                .simultaneousGesture(
                    LongPressGesture().onEnded { _ in
                        held = true
                        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                        onLongPress()
                    },
                    isEnabled: enabled
                )
                .accessibilityAction(named: "More", onLongPress)
        } else {
            Button(action: action) { content() }
                .buttonStyle(PressStyle())
                .disabled(!enabled)
        }
    }
}

struct KovaButton<Leading: View>: View {
    let label: String
    let kind: ButtonKind
    let icon: Icon?
    let enabled: Bool
    let wide: Bool
    let onLongClick: (() -> Void)?
    let leading: Leading
    let onClick: () -> Void

    init(
        _ label: String,
        kind: ButtonKind = .plain,
        icon: Icon? = nil,
        enabled: Bool = true,
        wide: Bool = false,
        onLongClick: (() -> Void)? = nil,
        @ViewBuilder leading: () -> Leading = { EmptyView() },
        onClick: @escaping () -> Void
    ) {
        self.label = label
        self.kind = kind
        self.icon = icon
        self.enabled = enabled
        self.wide = wide
        self.onLongClick = onLongClick
        self.leading = leading()
        self.onClick = onClick
    }

    var body: some View {
        let waiting = kind == .primary && !enabled
        let color = waiting ? Palette.muted : kind.text
        HStack(spacing: Sizes.gap) {
            leading
            if let icon { Glyph(icon, color: color) }
            Line(label, style: .body.with(face: .medium), color: color)
        }
        .padding(.horizontal, Sizes.padding)
        .padding(.vertical, Sizes.gap)
        .frame(minWidth: minimumWidth, maxWidth: wide ? .infinity : nil, minHeight: Sizes.row)
        .background(waiting ? Palette.field : kind.background, in: Shapes.small)
        .pressable(enabled: enabled, onLongPress: onLongClick, action: onClick)
        .opacity(enabled || waiting ? 1 : disabledOpacity)
    }
}

struct IconButton: View {
    let icon: Icon
    let label: String
    var color = Palette.textSecondary
    var selected = false
    var enabled = true
    var onLongClick: (() -> Void)?
    let onClick: () -> Void

    init(
        _ icon: Icon,
        _ label: String,
        color: Color = Palette.textSecondary,
        selected: Bool = false,
        enabled: Bool = true,
        onLongClick: (() -> Void)? = nil,
        onClick: @escaping () -> Void
    ) {
        self.icon = icon
        self.label = label
        self.color = color
        self.selected = selected
        self.enabled = enabled
        self.onLongClick = onLongClick
        self.onClick = onClick
    }

    var body: some View {
        Glyph(icon, color: selected ? Palette.textBright : color)
            .frame(width: Sizes.row, height: Sizes.row)
            .background(selected ? Palette.selected : .clear, in: Shapes.small)
            .pressable(enabled: enabled, onLongPress: onLongClick, action: onClick)
            .opacity(enabled ? 1 : disabledOpacity)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label)
            .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
            .accessibilityAction { if enabled { onClick() } }
    }
}

struct TextLink: View {
    let label: String
    let onClick: () -> Void

    init(_ label: String, onClick: @escaping () -> Void) {
        self.label = label
        self.onClick = onClick
    }

    var body: some View {
        KovaText(label, style: .link)
            .padding(.vertical, Sizes.gap / 2)
            .frame(minHeight: Sizes.row)
            .pressable(action: onClick)
    }
}
