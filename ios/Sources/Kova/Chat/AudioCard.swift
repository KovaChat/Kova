import KovaCore
import SwiftUI

private let cardWidth: CGFloat = 360
private let barWidth: CGFloat = 3
private let barGap: CGFloat = 2
private let waveHeight: CGFloat = 32
private let smallestBar: CGFloat = 2
private let loudest: CGFloat = 1024
private let speeds: [Float] = [1, 1.5, 2]

struct AudioCard: View {
    let audio: Audio
    @Environment(\.chatActions) private var actions
    @State private var speed: Float = 1

    var body: some View {
        let player = actions?.player
        let current = player?.playback.flatMap { $0.key == audio.media.key ? $0 : nil }
        HStack(spacing: 0) {
            mainButton(current)
            VStack(alignment: .leading, spacing: 0) {
                if !audio.voice { Line(audio.name).padding(.top, Sizes.gap / 2) }
                if audio.voice, let waveform = audio.waveform, !waveform.isEmpty {
                    Waveform(levels: waveform, playback: current) { player?.seek($0) }
                } else if let current, let duration = current.durationMs, duration > 0 {
                    KovaSlider(
                        value: Double(current.positionMs) / Double(duration),
                        label: "Position"
                    ) { player?.seek(Int64($0 * Double(duration))) }
                }
                KovaText(statusText(current), style: .small).padding(.bottom, Sizes.gap / 2)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if audio.voice, current?.stage != .failed {
                Line(speed.truncatingRemainder(dividingBy: 1) == 0 ? "\(Int(speed))x" : "\(speed)x", style: .label)
                    .frame(minWidth: Sizes.row, minHeight: Sizes.row)
                    .pressable {
                        let index = speeds.firstIndex(of: speed) ?? 0
                        speed = speeds[(index + 1) % speeds.count]
                        if current != nil { player?.setSpeed(speed) }
                    }
                    .accessibilityLabel("Change the speed")
            } else {
                IconButton(Icons.download, "Download \(audio.name)") {
                    actions?.useFile(audio.media, audio.name, .save)
                }
            }
        }
        .frame(maxWidth: cardWidth)
        .background(Palette.field, in: Shapes.small)
        .padding(.top, Sizes.gap / 2)
    }

    private func mainButton(_ current: Playback?) -> some View {
        let name = audio.voice ? "voice message" : audio.name
        return switch current?.stage {
        case .loading: IconButton(Icons.close, "Cancel") { actions?.player.stop() }
        case .ready:
            IconButton(
                current?.playing == true ? Icons.pause : Icons.play,
                current?.playing == true ? "Pause" : "Play \(name)"
            ) { actions?.player.toggle() }
        case .failed, nil: IconButton(Icons.play, "Play \(name)") { actions?.listen(audio, speed: speed) }
        }
    }

    private func statusText(_ playback: Playback?) -> String {
        let length = playback?.durationMs.map { UInt64(max($0, 0)) } ?? audio.durationMs
        switch playback?.stage {
        case .loading: return "Loading \(Int((actions?.files.loading[audio.media.key] ?? 0) * 100))%"
        case .failed: return "Couldn't play this file. Try again, or download it."
        case .ready: return durationLabel(UInt64(max(playback?.positionMs ?? 0, 0))) + " / " + durationLabel(length)
        case nil: break
        }
        if audio.voice { return durationLabel(length) }
        return [length.map(durationLabel), sizeLabel(audio.size)]
            .compactMap(\.self).filter { !$0.isEmpty }.joined(separator: ", ")
    }
}

private struct Waveform: View {
    let levels: [UInt16]
    let playback: Playback?
    let onSeek: (Int64) -> Void
    @State private var width: CGFloat = 1
    @GestureState private var dragged: Double?

    var body: some View {
        let length = Double(playback?.durationMs ?? 0)
        let played = dragged ?? (length > 0 ? Double(playback?.positionMs ?? 0) / length : 0)
        Canvas { context, size in
            let step = barWidth + barGap
            let count = max(Int(size.width / step), 1)
            for index in 0..<count {
                let level = CGFloat(levels[index * levels.count / count]) / loudest
                let height = max(min(max(level, 0), 1) * size.height, smallestBar)
                let done = Double(index) / Double(count) < played
                let bar = CGRect(x: CGFloat(index) * step, y: (size.height - height) / 2, width: barWidth, height: height)
                context.fill(
                    Path(roundedRect: bar, cornerRadius: barWidth / 2),
                    with: .color(done ? Palette.text : Palette.dim)
                )
            }
        }
        .frame(height: waveHeight)
        .padding(.top, Sizes.gap / 2)
        .contentShape(Rectangle())
        .background { if length > 0 { KeepsSideways() } }
        .gesture(
            DragGesture(minimumDistance: 0)
                .updating($dragged) { drag, share, _ in share = place(drag) }
                .onEnded { onSeek(Int64(place($0) * length)) },
            isEnabled: length > 0
        )
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = max($0, 1) }
        .accessibilityElement()
        .accessibilityLabel("Position")
        .accessibilityValue("\(Int(played * 100)) percent")
        .accessibilityAdjustableAction { direction in
            let next = played + (direction == .increment ? 0.1 : -0.1)
            onSeek(Int64(min(max(next, 0), 1) * length))
        }
        .accessibilityHidden(length == 0)
    }

    private func place(_ drag: DragGesture.Value) -> Double {
        Double(min(max(drag.location.x / width, 0), 1))
    }
}
