import AVKit
import KovaCore
import SwiftUI

private let hideAfter = Duration.seconds(3)

struct VideoPage: View {
    let state: AppState
    let video: Video
    let size: CGSize
    let current: Bool
    @Binding var bars: Bool
    @State private var player: AVPlayer?
    @State private var failed = false
    @State private var playing = false
    @Environment(\.displayScale) private var scale

    var body: some View {
        let file = current ? state.files.opened(video.media.key) : nil
        ZStack {
            if let player {
                VideoPlayer(player: player)
                    .ignoresSafeArea(edges: .bottom)
                    .simultaneousGesture(TapGesture().onEnded { bars.toggle() })
                    .onReceive(player.publisher(for: \.timeControlStatus)) { playing = $0 == .playing }
                    .onReceive(player.publisher(for: \.currentItem?.status)) { status in
                        failed = status == .failed
                        if failed { bars = true }
                    }
            } else {
                poster
            }
            if failed {
                KovaText("Couldn't play this video. Save it and try another app.", align: .center)
                    .padding(Sizes.padding)
            } else if current, player == nil {
                Spinner()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .contentShape(Rectangle())
        .onChange(of: current, initial: true) { _, now in
            if now {
                state.player.pause()
                state.files.use(video.media, video.name, .play)
            } else {
                stop()
            }
        }
        .onDisappear(perform: stop)
        .task(id: file) {
            guard let file, player == nil else { return }
            let opened = AVPlayer(playerItem: AVPlayerItem(asset: playableAsset(file, video: true)))
            try? SoundSession.begin(.play)
            player = opened
            opened.play()
        }
        .task(id: bars && playing) {
            guard bars, playing else { return }
            try? await Task.sleep(for: hideAfter)
            if !Task.isCancelled { bars = false }
        }
    }

    @ViewBuilder private var poster: some View {
        if let poster = video.poster {
            let pixels = max(Int(size.width * scale), 1)
            Loaded(store: state.pictures, media: poster, variant: true, width: pixels) { slot in
                if let picture = slot.picture { PictureView(picture: picture, contentMode: .fit) }
            }
            .accessibilityHidden(true)
        }
    }

    private func stop() {
        if let player {
            player.pause()
            SoundSession.end(.play)
        }
        player = nil
        playing = false
        failed = false
    }
}
