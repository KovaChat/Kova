import AVFoundation
import KovaCore
import SwiftUI

private let stripHeight: CGFloat = 112
private let stripShape: CGFloat = 3 / 4
private let besideFrom: CGFloat = 560
private let tilesFrom: CGFloat = 340
private let tilesShare: CGFloat = 0.36

struct CallScreen: View {
    let state: AppState

    var body: some View {
        let model = state.call
        if let call = model.state, let device = state.device?.calls {
            VStack(spacing: 0) {
                Header(
                    state.placeName(call.roomId),
                    back: { model.show(false) },
                    backIcon: Icons.chevronDown,
                    backLabel: "Close call view",
                    actions: {
                        if call.camera { IconButton(Icons.replay, "Switch the camera") { device.flipCamera() } }
                        IconButton(Icons.message, "Show chat") {
                            model.show(false)
                            state.page = nil
                            state.openRoom(call.roomId)
                        }
                    }
                )
                .overlay(alignment: .bottomLeading) {
                    CallStatus(model: model).padding(.leading, Sizes.row + Sizes.gap * 1.5).padding(.bottom, Sizes.gap / 2)
                }
                CallSpace(state: state, call: call, front: device.front)
                CallControls(state: state, call: call, device: device)
            }
            .background(Palette.background.ignoresSafeArea())
            .accessibilityAction(.escape) { goBack(model) }
        }
    }

    private func goBack(_ model: CallModel) {
        if model.sounds.shown, model.sounds.editor != nil {
            model.sounds.close()
        } else if model.sounds.shown {
            model.sounds.show(false)
        } else if model.focused != nil {
            model.focused = nil
        } else {
            model.show(false)
        }
    }
}

private struct CallSpace: View {
    let state: AppState
    let call: CallState
    let front: Bool
    @State private var size = CGSize.zero

    var body: some View {
        let sounding = call.sounds && state.call.sounds.shown
        let beside = sounding && size.width >= besideFrom
        let above = sounding && !beside
        let layout = beside ? AnyLayout(HStackLayout(spacing: 0)) : AnyLayout(VStackLayout(spacing: 0))
        layout {
            if !above || size.height >= tilesFrom {
                CallTiles(call: call, model: state.call, front: front, small: above) {
                    state.show(.sound(userId: $0.userId, name: $0.name))
                }
                .frame(maxWidth: .infinity, maxHeight: above ? size.height * tilesShare : .infinity)
            }
            if sounding {
                SoundPanel(state: state, call: call).frame(maxWidth: beside ? Sizes.sidePane : .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
    }
}

private struct CallTiles: View {
    let call: CallState
    let model: CallModel
    let front: Bool
    let small: Bool
    let onSound: (Tile) -> Void

    var body: some View {
        let all = tiles(call)
        let mirrored = { (tile: Tile) in tile.own && !tile.screen && front }
        Group {
            if let main = all.first(where: { $0.key == model.focused }) {
                VStack(spacing: Sizes.gap) {
                    CallTile(tile: main, mirrored: mirrored(main), onSound: { onSound(main) }) { model.focused = nil }
                    if all.count > 1, !small {
                        ScrollView(.horizontal) {
                            HStack(spacing: Sizes.gap) {
                                ForEach(all.filter { $0 != main }) { tile in
                                    CallTile(tile: tile, mirrored: mirrored(tile), onSound: { onSound(tile) }) { model.focused = tile.key }
                                        .frame(width: stripHeight * stripShape, height: stripHeight)
                                        .movingTile()
                                }
                            }
                            .animation(Motion.move(Motion.Time.tiles), value: all.map(\.key))
                        }
                        .frame(height: stripHeight)
                    }
                }
            } else {
                TileLayout {
                    ForEach(all) { tile in
                        CallTile(tile: tile, mirrored: mirrored(tile), onSound: { onSound(tile) }) { model.focused = tile.key }
                            .movingTile()
                    }
                }
                .animation(Motion.move(Motion.Time.tiles), value: all.map(\.key))
            }
        }
        .padding(Sizes.gap)
    }
}

private extension View {
    func movingTile() -> some View {
        geometryGroup().transition(.asymmetric(insertion: .opacity, removal: .identity))
    }
}

struct CallControls: View {
    let state: AppState
    let call: CallState
    let device: CallDevice
    @State private var choosing = false

    var body: some View {
        let model = state.call
        let colored = { (on: Bool) in on ? Palette.text : Palette.error }
        HStack {
            Spacer()
            IconButton(call.muted ? Icons.microphoneOff : Icons.microphone, call.muted ? "Unmute" : "Mute", color: colored(!call.muted)) {
                if AVAudioApplication.shared.recordPermission != .granted {
                    withMicrophone(state) { device.microphoneAllowed() }
                }
                model.toggleMute()
            }
            Spacer()
            IconButton(call.deafened ? Icons.headphonesOff : Icons.headphones, call.deafened ? "Undeafen" : "Deafen", color: colored(!call.deafened)) {
                model.toggleDeafen()
            }
            Spacer()
            IconButton(call.camera ? Icons.video : Icons.videoOff, call.camera ? "Turn off camera" : "Turn on camera", color: Palette.text, selected: call.camera) {
                if call.camera { state.client.setCamera(on: false) } else { askCamera() }
            }
            Spacer()
            if call.sounds {
                IconButton(Icons.music, "Soundboard", color: Palette.text, selected: model.sounds.shown) {
                    UIApplication.shared.hideKeyboard()
                    model.sounds.show(!model.sounds.shown)
                }
                Spacer()
            }
            IconButton(routeIcon(device.routes.chosen), "Sound output", color: Palette.text) { choosing = true }
            Spacer()
            IconButton(Icons.hangUp, "Disconnect", color: Palette.error) { state.client.leaveCall() }
            Spacer()
        }
        .padding(.vertical, Sizes.gap)
        .overlay {
            if choosing {
                Sheet(title: "Sound output", onClosed: { choosing = false }) { sheet in
                    ForEach(device.routes.routes) { route in
                        RadioRow(route.name, selected: route.kind == device.routes.chosen) {
                            sheet.close { device.routes.choose(route) }
                        }
                    }
                }
            }
        }
    }

    private func askCamera() {
        let allowed = {
            state.client.setCamera(on: true)
        }
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized: allowed()
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .video) { granted in
                Task { @MainActor in
                    if granted { allowed() } else { refused() }
                }
            }
        default: refused()
        }
    }

    private func refused() {
        state.toasts.error("Kova may not use the camera. You can allow it in the settings of your phone.")
    }

    private func routeIcon(_ kind: RouteKind?) -> Icon {
        switch kind {
        case .bluetooth, .wired: Icons.headphones
        case .earpiece: Icons.phone
        case .speaker, nil: Icons.volume
        }
    }
}
