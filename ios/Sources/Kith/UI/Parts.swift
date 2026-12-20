import SwiftUI

struct ChoiceBar: View {
    let labels: [String]
    let selected: Int
    let onSelect: (Int) -> Void

    var body: some View {
        HStack(spacing: 0) {
            ForEach(Array(labels.enumerated()), id: \.offset) { index, label in
                let chosen = index == selected
                Line(label, color: chosen ? Palette.textBright : Palette.textSecondary)
                    .padding(.horizontal, Sizes.gap)
                    .frame(maxWidth: .infinity, minHeight: Sizes.row)
                    .background(chosen ? Palette.selected : .clear, in: Shapes.small)
                    .pressable { onSelect(index) }
                    .accessibilityAddTraits(chosen ? .isSelected : [])
            }
        }
        .background(Palette.field, in: Shapes.small)
    }
}

struct SectionLabel: View {
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        KithText(text, style: .heading)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Sizes.fieldPadding)
            .padding(.top, Sizes.padding)
            .padding(.bottom, Sizes.gap / 2)
            .accessibilityAddTraits(.isHeader)
    }
}

struct Note: View {
    let text: String
    var color = Palette.muted

    init(_ text: String, color: Color = Palette.muted) {
        self.text = text
        self.color = color
    }

    var body: some View {
        KithText(text, style: .label, color: color)
            .padding(.horizontal, Sizes.fieldPadding)
            .padding(.vertical, Sizes.gap / 2)
    }
}

struct Separator: View {
    var body: some View {
        Palette.line.frame(maxWidth: .infinity).frame(height: Sizes.line)
    }
}

struct Spinner: View {
    var size: CGFloat = 24
    @State private var turned = false

    var body: some View {
        let width = size / 8
        ZStack {
            Circle().stroke(Palette.textSecondary.opacity(0.25), lineWidth: width)
            Circle()
                .trim(from: 0, to: 0.25)
                .stroke(Palette.textSecondary, style: StrokeStyle(lineWidth: width, lineCap: .round))
                .rotationEffect(.degrees(turned ? 270 : -90))
                .animation(Motion.spin, value: turned)
        }
        .padding(width / 2)
        .frame(width: size, height: size)
        .onAppear { turned = true }
        .accessibilityElement()
        .accessibilityLabel("Loading")
    }
}

struct MessageSkeleton: View {
    private let rows = 8
    private let widths: [CGFloat] = [0.8, 0.5, 0.65, 0.35]

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.padding) {
            ForEach(0..<rows, id: \.self) { row in
                HStack(alignment: .top, spacing: Sizes.fieldPadding) {
                    Shapes.small
                        .fill(Palette.field)
                        .frame(width: Sizes.avatarTimeline, height: Sizes.avatarTimeline)
                    VStack(alignment: .leading, spacing: Sizes.gap) {
                        bar(0.25)
                        bar(widths[row % widths.count])
                    }
                }
            }
        }
        .padding(Sizes.padding)
        .pulsing()
        .accessibilityElement()
        .accessibilityLabel("Loading messages")
    }

    private func bar(_ width: CGFloat) -> some View {
        Shapes.small
            .fill(Palette.field)
            .frame(height: Sizes.fieldPadding)
            .containerRelativeFrame(.horizontal, alignment: .leading) { length, _ in
                (length - Sizes.avatarTimeline - Sizes.padding * 3) * width
            }
    }
}

private struct Pulsing: ViewModifier {
    @State private var bright = false

    func body(content: Content) -> some View {
        content
            .opacity(bright ? 1 : 0.45)
            .animation(Motion.pulse, value: bright)
            .onAppear { bright = true }
    }
}

extension View {
    func pulsing() -> some View { modifier(Pulsing()) }
}

struct Wordmark: View {
    private let height: CGFloat = 48

    var body: some View {
        Image(uiImage: UIImage(named: "Wordmark") ?? UIImage())
            .resizable()
            .scaledToFit()
            .frame(height: height)
            .accessibilityLabel("Kith")
    }
}

struct KithMark: View {
    let size: CGFloat
    private let box: CGFloat = 96
    private let stem = CGRect(x: 19, y: 18, width: 14, height: 60)
    private let arrow: [CGPoint] = [
        CGPoint(x: 60, y: 18), CGPoint(x: 77, y: 18), CGPoint(x: 56, y: 43), CGPoint(x: 56, y: 53),
        CGPoint(x: 77, y: 78), CGPoint(x: 60, y: 78), CGPoint(x: 39, y: 53), CGPoint(x: 39, y: 43),
    ]

    var body: some View {
        Canvas { context, canvas in
            context.scaleBy(x: canvas.width / box, y: canvas.height / box)
            context.fill(Path(stem), with: .color(Palette.text))
            context.fill(Path { $0.addLines(arrow) }, with: .color(Palette.accent))
        }
        .frame(width: size, height: size)
        .accessibilityLabel("Kith")
    }
}

extension View {
    func measuringRoom(_ room: Binding<CGFloat>) -> some View {
        // Without minWidth, content wider than the room would widen the frame that measures it.
        frame(minWidth: 0, maxWidth: .infinity, alignment: .topLeading)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { room.wrappedValue = max($0, 1) }
    }
}
