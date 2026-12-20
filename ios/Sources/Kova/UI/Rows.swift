import SwiftUI

struct ListRow<Leading: View, Trailing: View>: View {
    let title: String
    var detail: String?
    var detailLines: Int?
    var titleLines: Int?
    var color = Palette.text
    var selected = false
    var enabled = true
    var onLongClick: (() -> Void)?
    var onClick: (() -> Void)?
    let leading: Leading
    let trailing: Trailing

    init(
        _ title: String,
        detail: String? = nil,
        detailLines: Int? = nil,
        titleLines: Int? = nil,
        color: Color = Palette.text,
        selected: Bool = false,
        enabled: Bool = true,
        onLongClick: (() -> Void)? = nil,
        onClick: (() -> Void)? = nil,
        @ViewBuilder leading: () -> Leading = { EmptyView() },
        @ViewBuilder trailing: () -> Trailing = { EmptyView() }
    ) {
        self.title = title
        self.detail = detail
        self.detailLines = detailLines
        self.titleLines = titleLines ?? (detail == nil ? 2 : 1)
        self.color = color
        self.selected = selected
        self.enabled = enabled
        self.onLongClick = onLongClick
        self.onClick = onClick
        self.leading = leading()
        self.trailing = trailing()
    }

    var body: some View {
        RowFrame(selected: selected, enabled: enabled, onLongClick: onLongClick, onClick: onClick) {
            leading
            VStack(alignment: .leading, spacing: 0) {
                KovaText(title, color: color, lines: titleLines)
                if let detail {
                    KovaText(detail, style: .label, color: Palette.muted, lines: detailLines)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            trailing
        }
    }
}

private struct RowFrame<Content: View>: View {
    var selected = false
    var enabled = true
    var onLongClick: (() -> Void)?
    var onClick: (() -> Void)?
    @ViewBuilder let content: () -> Content

    var body: some View {
        let row = HStack(spacing: Sizes.fieldPadding, content: content)
            .padding(.horizontal, Sizes.fieldPadding)
            .padding(.vertical, Sizes.gap)
            .frame(maxWidth: .infinity, minHeight: Sizes.row)
            .background(selected ? Palette.selected : .clear, in: Shapes.small)
            .contentShape(Rectangle())
            .opacity(enabled ? 1 : disabledOpacity)
        if let onClick {
            row.pressable(enabled: enabled, onLongPress: onLongClick, action: onClick)
        } else {
            row
        }
    }
}

struct MenuRow: View {
    let icon: Icon?
    let label: String
    var danger = false
    var enabled = true
    var detail: String?
    var opens = false
    var checked = false
    let onClick: () -> Void

    init(
        _ icon: Icon?,
        _ label: String,
        danger: Bool = false,
        enabled: Bool = true,
        detail: String? = nil,
        opens: Bool = false,
        checked: Bool = false,
        onClick: @escaping () -> Void
    ) {
        self.icon = icon
        self.label = label
        self.danger = danger
        self.enabled = enabled
        self.detail = detail
        self.opens = opens
        self.checked = checked
        self.onClick = onClick
    }

    var body: some View {
        ListRow(
            label,
            detail: detail,
            color: danger ? Palette.error : Palette.text,
            enabled: enabled,
            onClick: onClick
        ) {
            if let icon { Glyph(icon, color: danger ? Palette.error : Palette.textSecondary) }
        } trailing: {
            if opens { Glyph(Icons.chevronRight, color: Palette.muted) }
            if checked { Glyph(Icons.check) }
        }
        .accessibilityAddTraits(checked ? .isSelected : [])
    }
}

struct SwitchRow: View {
    let title: String
    let on: Bool
    var detail: String?
    var enabled = true
    var allowed = true
    var states = (on: "On", off: "Off")
    let onChange: (Bool) -> Void

    init(
        _ title: String,
        on: Bool,
        detail: String? = nil,
        enabled: Bool = true,
        allowed: Bool = true,
        states: (on: String, off: String) = ("On", "Off"),
        onChange: @escaping (Bool) -> Void
    ) {
        self.title = title
        self.on = on
        self.detail = detail
        self.enabled = enabled
        self.allowed = allowed
        self.states = states
        self.onChange = onChange
    }

    var body: some View {
        if allowed {
            RowFrame(enabled: enabled, onClick: { onChange(!on) }) {
                RowText(title: title, detail: detail)
                SwitchMark(on: on)
            }
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isToggle)
            .accessibilityValue(on ? "On" : "Off")
        } else {
            RowFrame {
                RowText(title: title, detail: detail)
                Line(on ? states.on : states.off, style: .label, color: Palette.muted)
            }
            .accessibilityElement(children: .combine)
        }
    }
}

struct RadioRow: View {
    let title: String
    let selected: Bool
    var detail: String?
    var enabled = true
    let onSelect: () -> Void

    init(
        _ title: String,
        selected: Bool,
        detail: String? = nil,
        enabled: Bool = true,
        onSelect: @escaping () -> Void
    ) {
        self.title = title
        self.selected = selected
        self.detail = detail
        self.enabled = enabled
        self.onSelect = onSelect
    }

    var body: some View {
        RowFrame(enabled: enabled, onClick: onSelect) {
            RadioMark(selected: selected)
            RowText(title: title, detail: detail)
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

struct CheckRow: View {
    let title: String
    let checked: Bool
    var detail: String?
    var enabled = true
    let onChange: (Bool) -> Void

    init(
        _ title: String,
        checked: Bool,
        detail: String? = nil,
        enabled: Bool = true,
        onChange: @escaping (Bool) -> Void
    ) {
        self.title = title
        self.checked = checked
        self.detail = detail
        self.enabled = enabled
        self.onChange = onChange
    }

    var body: some View {
        RowFrame(enabled: enabled, onClick: { onChange(!checked) }) {
            CheckMark(checked: checked)
            RowText(title: title, detail: detail)
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isToggle)
        .accessibilityValue(checked ? "On" : "Off")
    }
}

private struct RowText: View {
    let title: String
    let detail: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            KovaText(title)
            if let detail { KovaText(detail, style: .label, color: Palette.muted) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
