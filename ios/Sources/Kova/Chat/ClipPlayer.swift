import AVFoundation
import KovaCore
import SwiftUI

struct Playback: Equatable {
    enum Stage { case loading, ready, failed }

    let key: String
    var stage = Stage.loading
    var playing = false
    var positionMs: Int64 = 0
    var durationMs: Int64?
}

@MainActor @Observable
final class ClipPlayer {
    private static let interval = CMTime(value: 1, timescale: 10)
    private(set) var playback: Playback?
    @ObservationIgnored private let player = AVPlayer()
    @ObservationIgnored private var watcher: Any?
    @ObservationIgnored private var ended: NSObjectProtocol?
    @ObservationIgnored private var status: NSKeyValueObservation?
    @ObservationIgnored private var control: NSKeyValueObservation?
    @ObservationIgnored private var speed: Float = 1

    init() {
        control = player.observe(\.timeControlStatus) { [weak self] _, _ in
            Task { @MainActor in self?.controlChanged() }
        }
    }

    func wait(for key: String) {
        clear()
        playback = Playback(key: key)
    }

    func handle(_ event: MediaEvent) {
        switch event {
        case .playable(let key, let path): opened(key, URL(fileURLWithPath: path))
        case .failed(let key, _): if waits(for: key) { playback?.stage = .failed }
        case .opened, .progress, .saved: break
        }
    }

    func opened(_ key: String, _ file: URL) {
        guard waits(for: key) else { return }
        let item = AVPlayerItem(asset: playableAsset(file, video: false))
        playback?.stage = .ready
        player.replaceCurrentItem(with: item)
        status = item.observe(\.status) { [weak self] item, _ in
            Task { @MainActor in self?.statusChanged(item) }
        }
        watcher = player.addPeriodicTimeObserver(forInterval: Self.interval, queue: .main) { [weak self] time in
            MainActor.assumeIsolated { self?.moved(time) }
        }
        ended = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.seek(0) }
        }
        resume()
    }

    func toggle() {
        guard let playback, playback.stage == .ready else { return }
        if playback.playing { pause() } else { resume() }
    }

    func pause() {
        guard playback?.playing == true else { return }
        player.pause()
        rested()
    }

    func seek(_ positionMs: Int64) {
        guard playback?.stage == .ready else { return }
        player.seek(to: CMTime(value: positionMs, timescale: 1000), toleranceBefore: .zero, toleranceAfter: .zero)
        playback?.positionMs = positionMs
    }

    func setSpeed(_ value: Float) {
        speed = value
        if playback?.playing == true { player.rate = value }
    }

    func stop() {
        clear()
        SoundSession.end(.play)
    }

    private func waits(for key: String) -> Bool { playback?.key == key && playback?.stage == .loading }

    private func resume() {
        if let playback, let duration = playback.durationMs, playback.positionMs >= duration { seek(0) }
        try? SoundSession.begin(.play)
        player.playImmediately(atRate: speed)
        playback?.playing = true
    }

    private func rested() {
        playback?.playing = false
        SoundSession.end(.play)
    }

    private func clear() {
        player.pause()
        player.replaceCurrentItem(with: nil)
        if let watcher { player.removeTimeObserver(watcher) }
        if let ended { NotificationCenter.default.removeObserver(ended) }
        watcher = nil
        ended = nil
        status = nil
        playback = nil
    }

    // The system also pauses the player: at the end, for a phone call, or when headphones are pulled out.
    private func controlChanged() {
        if playback?.playing == true, player.timeControlStatus == .paused { rested() }
    }

    private func moved(_ time: CMTime) {
        guard let playback, playback.playing, time.isNumeric else { return }
        self.playback?.positionMs = Int64(time.seconds * 1000)
        if let item = player.currentItem { measure(item) }
    }

    private func measure(_ item: AVPlayerItem) {
        guard item.duration.isNumeric else { return }
        playback?.durationMs = Int64(item.duration.seconds * 1000)
    }

    private func statusChanged(_ item: AVPlayerItem) {
        guard item === player.currentItem else { return }
        switch item.status {
        case .readyToPlay: measure(item)
        case .failed:
            playback?.stage = .failed
            rested()
        default: break
        }
    }
}
