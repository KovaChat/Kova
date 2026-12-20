import KovaCore
import SwiftUI

private let ring: CGFloat = 2
private let stateIcon: CGFloat = 14
private let largeFrom: CGFloat = 160
private let largeAvatar: CGFloat = 96
private let inset: CGFloat = 6

struct CallTile: View {
    let tile: Tile
    let mirrored: Bool
    var onSound: (() -> Void)?
    let onClick: () -> Void
    @Environment(\.call) private var call
    @Environment(\.people) private var people
    @State private var height: CGFloat = 0

    var body: some View {
        let sound = tile.own ? nil : onSound
        let person = call?.volumes.of(tile.userId)
        let speaking = tile.voice?.speaking == true
        ZStack {
            Palette.surface
            if tile.screen && tile.feed == nil {
                if let call { KovaButton("Watch stream", kind: .primary) { call.watch(tile.device, true) } }
            } else if let feed = tile.feed {
                VideoView(feedId: feed, mirrored: mirrored).padding(ring).id("\(feed) \(mirrored)")
            } else {
                Avatar(tile.userId, tile.avatar, size: height >= largeFrom ? largeAvatar : Sizes.avatarTimeline)
            }
        }
        .overlay(alignment: .topLeading) {
            if tile.screen {
                Line("LIVE", style: .small, color: Palette.live)
                    .padding(.horizontal, inset)
                    .background(Palette.background, in: Shapes.small)
                    .padding(inset)
            } else if let playing = tile.sound {
                Line(playing, style: .small, color: Palette.text)
                    .padding(.horizontal, inset)
                    .background(Palette.background, in: Shapes.small)
                    .padding(inset)
                    .accessibilityLabel("Plays \(playing)")
            }
        }
        .overlay(alignment: .topTrailing) {
            if tile.screen, let sound, tile.feed != nil {
                let silent = person?.stream == 0 || person?.muted == true
                HStack(spacing: 0) {
                    IconButton(silent ? Icons.volumeOff : Icons.volume, "Stream volume", color: silent ? Palette.error : Palette.text, onClick: sound)
                    IconButton(Icons.close, "Stop watching", color: Palette.text) { call?.watch(tile.device, false) }
                }
            }
        }
        .overlay(alignment: .bottomLeading) {
            HStack(spacing: inset) {
                if tile.screen { Glyph(Icons.screenShare, size: stateIcon, label: "Screen") }
                Line(people?.name(tile.userId, tile.name) ?? tile.name, style: .small, color: Palette.text)
                if !tile.screen && person?.muted == true { SilencedMark() }
                if let voice = tile.voice { VoiceMarks(voice: voice) }
            }
            .padding(.horizontal, inset)
            .padding(.vertical, inset / 3)
            .background(Palette.background, in: Shapes.small)
            .padding(inset)
        }
        .clipShape(Shapes.panel)
        .overlay { Shapes.panel.strokeBorder(speaking ? Palette.live : Palette.surface, lineWidth: ring) }
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
        .contentShape(Rectangle())
        .onTapGesture(perform: onClick)
        .onLongPressGesture { sound?() }
        .accessibilityElement(children: .contain)
        .accessibilityAction(named: "Volume") { sound?() }
    }
}

struct SilencedMark: View {
    var body: some View {
        Glyph(Icons.volumeOff, size: stateIcon, color: Palette.error, label: "Muted for you")
    }
}

struct VoiceMarks: View {
    let voice: Voice

    var body: some View {
        if voice.screenShare { Glyph(Icons.screenShare, size: stateIcon, color: Palette.muted, label: "Shares a screen") }
        if voice.camera { Glyph(Icons.video, size: stateIcon, color: Palette.muted, label: "Camera on") }
        if voice.deafened {
            Glyph(Icons.headphonesOff, size: stateIcon, color: Palette.error, label: "Deafened")
        } else if voice.muted {
            Glyph(Icons.microphoneOff, size: stateIcon, color: Palette.error, label: "Muted")
        }
    }
}

struct SoundSheet: View {
    let state: AppState
    let userId: String
    let name: String
    let onClosed: () -> Void

    var body: some View {
        let volumes = state.call.volumes
        let person = volumes.of(userId)
        let shares = state.call.state?.participants.contains { $0.userId == userId && $0.screenShare } ?? false
        Sheet(title: name, onClosed: onClosed) { _ in
            VolumeRow(label: "Volume", value: Int(person.voice), onSettled: { volumes.save(userId) }) {
                var next = volumes.of(userId)
                next.voice = UInt32($0)
                volumes.change(userId, next)
            }
            if shares {
                VolumeRow(label: "Stream volume", value: Int(person.stream), onSettled: { volumes.save(userId) }) {
                    var next = volumes.of(userId)
                    next.stream = UInt32($0)
                    volumes.change(userId, next)
                }
            }
            VolumeRow(label: "Soundboard volume", value: Int(person.soundboard), onSettled: { volumes.save(userId) }) {
                var next = volumes.of(userId)
                next.soundboard = UInt32($0)
                volumes.change(userId, next)
            }
            SwitchRow("Mute for me", on: person.muted, detail: "You hear nothing from them. They can't see it.") {
                var next = person
                next.muted = $0
                volumes.change(userId, next)
                volumes.save(userId)
            }
        }
    }
}

private struct VolumeRow: View {
    private static let most = 200
    let label: String
    let value: Int
    let onSettled: () -> Void
    let onChange: (Int) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                KovaText(label)
                Spacer()
                Line("\(value)%", style: .label)
            }
            KovaSlider(value: Double(value) / Double(Self.most), label: label, onSettled: onSettled) {
                onChange(Int(($0 * Double(Self.most)).rounded()))
            }
        }
        .padding(.horizontal, Sizes.fieldPadding)
    }
}
