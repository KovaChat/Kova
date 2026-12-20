import SwiftUI

private let switchSize = CGSize(width: 44, height: 24)
private let knob: CGFloat = 18
private let knobGap: CGFloat = 3
private let ring: CGFloat = 20
private let dot: CGFloat = 10
private let track: CGFloat = 4
private let thumb: CGFloat = 16

struct SwitchMark: View {
    let on: Bool

    var body: some View {
        Capsule()
            .fill(on ? Palette.accent : Palette.selected)
            .frame(width: switchSize.width, height: switchSize.height)
            .overlay(alignment: on ? .trailing : .leading) {
                Circle()
                    .fill(on ? Palette.onAccent : Palette.textSecondary)
                    .frame(width: knob, height: knob)
                    .padding(.horizontal, knobGap)
            }
            .animation(Motion.toggle, value: on)
    }
}

struct RadioMark: View {
    let selected: Bool

    var body: some View {
        Circle()
            .strokeBorder(selected ? Palette.accent : Palette.dim, lineWidth: Sizes.line * 2)
            .frame(width: ring, height: ring)
            .overlay {
                if selected {
                    Circle().fill(Palette.accent).frame(width: dot, height: dot)
                }
            }
    }
}

struct CheckMark: View {
    let checked: Bool

    var body: some View {
        Glyph(
            checked ? Icons.checkboxChecked : Icons.checkbox,
            color: checked ? Palette.accent : Palette.dim
        )
    }
}

struct KovaSlider: View {
    let value: Double
    let label: String
    var onSettled: () -> Void = {}
    let onChange: (Double) -> Void

    private var shown: Double { min(max(value, 0), 1) }

    var body: some View {
        GeometryReader { space in
            let width = max(space.size.width, 1)
            ZStack(alignment: .leading) {
                Shapes.small.fill(Palette.selected).frame(height: track)
                Shapes.small.fill(Palette.textSecondary).frame(width: width * shown, height: track)
                Shapes.small
                    .fill(Palette.text)
                    .frame(width: thumb, height: thumb)
                    .offset(x: (width - thumb) * shown)
            }
            .frame(height: Sizes.row)
            .contentShape(Rectangle())
            .background(KeepsSideways())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { onChange(min(max($0.location.x / width, 0), 1)) }
                    .onEnded { _ in onSettled() }
            )
        }
        .frame(height: Sizes.row)
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityValue("\(Int(shown * 100)) percent")
        .accessibilityAdjustableAction { direction in
            onChange(min(max(value + (direction == .increment ? 0.1 : -0.1), 0), 1))
            onSettled()
        }
    }
}
