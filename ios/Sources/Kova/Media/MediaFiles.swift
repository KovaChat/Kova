import KovaCore
import SwiftUI

enum Use { case save, share, open, play }

@MainActor @Observable
final class MediaFiles {
    private struct Wanted {
        let media: MediaRef
        var use: (kind: Use, name: String)?
        var listening = false
    }

    @ObservationIgnored private let client: Client
    @ObservationIgnored private let toasts: Toasts
    private(set) var loading: [String: Double] = [:]
    private(set) var files: [String: URL] = [:]
    @ObservationIgnored private var playable: [String: URL] = [:]
    @ObservationIgnored private var wanted: [String: Wanted] = [:]

    init(_ client: Client, _ toasts: Toasts) {
        self.client = client
        self.toasts = toasts
    }

    func opened(_ key: String) -> URL? { files[key] }

    func use(_ media: MediaRef, _ name: String, _ use: Use) {
        if let file = files[media.key] {
            take(file, name, use)
        } else if wanted[media.key] != nil {
            wanted[media.key]?.use = (use, name)
        } else {
            start(Wanted(media: media, use: (use, name)))
        }
    }

    func listen(_ media: MediaRef) -> URL? {
        if let file = playable[media.key] { return file }
        if wanted[media.key] != nil {
            wanted[media.key]?.listening = true
        } else {
            start(Wanted(media: media, listening: true))
        }
        return nil
    }

    func handle(_ event: MediaEvent) {
        switch event {
        case .progress(let key, let received, let total):
            if let total, total > 0, loading[key] != nil {
                loading[key] = min(Double(received) / Double(total), 1)
            }
        case .opened(let key, let path):
            let file = URL(fileURLWithPath: path)
            files[key] = file
            guard let done = finish(key) else { return }
            if done.listening { start(Wanted(media: done.media, listening: true)) }
            if let use = done.use { take(file, use.name, use.kind) }
        case .playable(let key, let path):
            playable[key] = URL(fileURLWithPath: path)
            if let done = finish(key), let use = done.use { self.use(done.media, use.name, use.kind) }
        case .failed(let key, let error):
            if finish(key) != nil { toasts.error(error.message) }
        case .saved: break
        }
    }

    func close() {
        let keys = Set(files.keys).union(playable.keys)
        guard !keys.isEmpty else { return }
        for key in keys where wanted[key] == nil { client.media(command: .close(value: key)) }
        files = [:]
        playable = [:]
        Task { await forgetShared() }
    }

    func forget() {
        wanted = [:]
        loading = [:]
        close()
    }

    // The core runs one download per file, so a file that is wanted in both forms loads in two steps.
    private func start(_ next: Wanted) {
        wanted[next.media.key] = next
        loading[next.media.key] = 0
        client.media(command: next.listening ? .play(value: next.media) : .open(value: next.media))
    }

    private func finish(_ key: String) -> Wanted? {
        loading[key] = nil
        return wanted.removeValue(forKey: key)
    }

    private func take(_ file: URL, _ name: String, _ use: Use) {
        switch use {
        case .play: break
        case .save:
            Task {
                switch await saveForUser(file, name) {
                case .done: toasts.info("Saved to your phone.")
                case .cancelled: break
                case .denied:
                    toasts.error("Kova may not add to your photos. Allow it in the Settings app.")
                case .failed:
                    toasts.error("Couldn't save the file. Check the free space of your phone.")
                }
            }
        case .share:
            Task { if !(await share(file, name)) { toasts.error("Couldn't share the file.") } }
        case .open:
            Task {
                if !(await openElsewhere(file, name)) {
                    toasts.error("There is no app on this phone that opens this file.")
                }
            }
        }
    }
}
