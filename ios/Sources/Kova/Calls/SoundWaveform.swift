import SwiftUI

private let height: CGFloat = 72
private let overviewHeight: CGFloat = 24
private let inset: CGFloat = 32
private let touch: CGFloat = 44
private let handle: CGFloat = 8
private let bar: CGFloat = 3
private let step: CGFloat = 5
private let smallestBar: CGFloat = 2
private let line: CGFloat = 2
private let drawEvery = 1.0 / 30
private let nudge: Int64 = 100
private let lookNudge: Int64 = 10_000

private func drawBars(
    _ canvas: GraphicsContext, _ peaks: ArraySlice<Float>, in space: CGRect, chosen: (CGFloat) -> Bool
) {
    let bars = grouped(peaks, into: max(Int(space.width / step), 1))
    for (index, peak) in bars.enumerated() {
        let tall = max(min(CGFloat(peak), 1) * space.height, smallestBar)
        let x = space.minX + space.width * CGFloat(index) / CGFloat(bars.count)
        let shape = CGRect(x: x, y: space.midY - tall / 2, width: bar, height: tall)
        canvas.fill(
            Path(roundedRect: shape, cornerRadius: bar / 2),
            with: .color(chosen(x + bar / 2) ? Palette.text : Palette.dim)
        )
    }
}

struct SoundOverview: View {
    let peaks: [Float]
    let cut: SoundCut
    let onChange: (SoundCut) -> Void
    @State private var width: CGFloat = 1

    private var track: CGFloat { max(width - inset * 2, 1) }

    var body: some View {
        Canvas { canvas, size in
            let space = CGRect(x: inset, y: (size.height - overviewHeight) / 2, width: track, height: overviewHeight)
            let start = inset + track * CGFloat(cut.window) / CGFloat(max(cut.duration, 1))
            let end = start + track * CGFloat(cut.span) / CGFloat(max(cut.duration, 1))
            canvas.fill(
                Path(CGRect(x: start, y: space.minY, width: end - start, height: space.height)),
                with: .color(Palette.selected)
            )
            drawBars(canvas, peaks[...], in: space) { $0 >= start && $0 <= end }
        }
        .frame(maxWidth: .infinity)
        .frame(height: touch)
        .contentShape(Rectangle())
        .gesture(
            DragGesture(minimumDistance: 0).onChanged { value in
                let middle = (value.location.x - inset) / track * CGFloat(cut.duration)
                onChange(cut.looking(at: Int64(middle)))
            }
        )
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        .accessibilityElement()
        .accessibilityLabel("Shown part of the file")
        .accessibilityValue("From \(soundLength(cut.window)) of \(soundLength(cut.duration))")
        .accessibilityAdjustableAction { direction in
            let change = direction == .increment ? lookNudge : -lookNudge
            onChange(cut.looking(at: cut.window + cut.span / 2 + change))
        }
    }
}

private struct Grab {
    let at: CGPoint
    let part: CutPart
    let cut: SoundCut
}

struct SoundWaveform: View {
    let peaks: [Float]
    let cut: SoundCut
    let playingSince: Date?
    let onChange: (SoundCut) -> Void
    @State private var width: CGFloat = 1
    @State private var grab: Grab?

    private var track: CGFloat { max(width - inset * 2, 1) }

    var body: some View {
        TimelineView(.animation(minimumInterval: drawEvery, paused: playingSince == nil)) { context in
            Canvas { canvas, size in draw(canvas, size, context.date) }
        }
        .overlay(alignment: .topLeading) { handles }
        .frame(maxWidth: .infinity)
        .frame(height: height)
        .contentShape(Rectangle())
        .gesture(
            DragGesture(minimumDistance: 0)
                .onChanged(drag)
                .onEnded { _ in grab = nil }
        )
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Waveform")
    }

    private var handles: some View {
        ZStack(alignment: .topLeading) {
            Handle(label: "Start of the sound", value: cut.start, at: place(cut.start) - touch / 2) { adjust(.start, $0) }
            Handle(label: "Chosen part", value: cut.length, at: place(cut.start + cut.length / 2) - touch / 2) {
                adjust(.whole, $0)
            }
            Handle(label: "End of the sound", value: cut.end, at: place(cut.end) - touch / 2) { adjust(.end, $0) }
        }
    }

    private func adjust(_ part: CutPart, _ direction: Int64) {
        onChange(cut.moved(part, by: direction * nudge))
    }

    private func place(_ ms: Int64) -> CGFloat {
        inset + track * CGFloat(ms - cut.window) / CGFloat(max(cut.span, 1))
    }

    private func drag(_ value: DragGesture.Value) {
        let held: Grab
        if let grab, grab.at == value.startLocation {
            held = grab
        } else {
            let part = cutPart(at: value.startLocation.x, start: place(cut.start), end: place(cut.end), touch: touch)
            held = Grab(at: value.startLocation, part: part, cut: cut)
            grab = held
        }
        let change = value.translation.width / track * CGFloat(cut.span)
        onChange(held.cut.moved(held.part, by: Int64(change)))
    }

    private func draw(_ canvas: GraphicsContext, _ size: CGSize, _ now: Date) {
        let (start, end) = (place(cut.start), place(cut.end))
        canvas.fill(
            Path(CGRect(x: start, y: 0, width: max(end - start, 1), height: size.height)),
            with: .color(Palette.selected)
        )
        let total = Int64(peaks.count)
        let first = Int(cut.window * total / max(cut.duration, 1))
        let last = Int((cut.window + cut.span) * total / max(cut.duration, 1))
        let space = CGRect(x: inset, y: Sizes.gap / 2, width: track, height: size.height - Sizes.gap)
        drawBars(canvas, peaks[first..<last], in: space) { $0 >= start && $0 <= end }
        for x in [start - handle, end] {
            let shape = Path(roundedRect: CGRect(x: x, y: 0, width: handle, height: size.height), cornerRadius: bar)
            canvas.fill(shape, with: .color(Palette.textBright))
        }
        if let playingSince {
            let played = Int64(max(now.timeIntervalSince(playingSince), 0) * 1000)
            let x = place(min(cut.start + played, cut.end))
            canvas.fill(
                Path(CGRect(x: x - line / 2, y: 0, width: line, height: size.height)),
                with: .color(Palette.textBright)
            )
        }
    }
}

private struct Handle: View {
    let label: String
    let value: Int64
    let at: CGFloat
    let onNudge: (Int64) -> Void

    var body: some View {
        Color.clear
            .frame(width: touch, height: height)
            .accessibilityElement()
            .accessibilityLabel(label)
            .accessibilityValue(soundLength(value))
            .accessibilityAdjustableAction { direction in
                switch direction {
                case .increment: onNudge(1)
                case .decrement: onNudge(-1)
                @unknown default: break
                }
            }
            .offset(x: at)
    }
}
