import KovaCore
import SwiftUI

@MainActor @Observable
final class PacksModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let toasts: Toasts
    private(set) var library: PackLibrary?
    private(set) var progress: String?
    @ObservationIgnored private var scope: String?
    @ObservationIgnored private var open = false

    init(_ client: Client, _ toasts: Toasts) {
        self.client = client
        self.toasts = toasts
    }

    func load(_ room: String?) {
        if room != scope { library = nil }
        scope = room
        open = true
        client.emoji(command: .loadLibrary(value: room))
    }

    func handle(_ event: EmojiEvent) {
        switch event {
        case .library(let found, let value): if found == scope { library = value }
        case .packsChanged: if open { client.emoji(command: .loadLibrary(value: scope)) }
        case .progress(let done, let total): progress = done < total ? "Uploading \(done) of \(total)" : nil
        case .edited(let value):
            progress = nil
            report(value)
            if open { client.emoji(command: .loadLibrary(value: scope)) }
        default: break
        }
    }

    func edit(_ pack: PackRef, _ edits: [PackEdit]) {
        client.emoji(command: .editPack(pack: pack, edits: edits))
    }

    func upload(_ pack: ManagedPack, _ paths: [String]) {
        var taken = Set(pack.entries.map(\.shortcode))
        let uploads = paths.map { path in
            let name = URL(fileURLWithPath: path).lastPathComponent
            let code = freeCode(shortcodeFromFileName(name: name), taken)
            taken.insert(code)
            return EmojiUpload(shortcode: code, path: path)
        }
        edit(pack.pack, [.upload(value: uploads)])
    }

    private func report(_ found: EditReport) {
        var lines: [String] = []
        if let first = found.added.first {
            lines.append(found.added.count == 1 ? "Added :\(first):." : "Added \(found.added.count) emoji.")
        }
        lines += found.renamed.map { ":\($0.id): was taken, so it is :\($0.name):." }
        lines += found.failed.map { "\($0.id) failed: \($0.name)." }
        if let error = found.error { lines.append(error) }
        let text = lines.isEmpty ? "Saved." : lines.joined(separator: " ")
        if found.failed.isEmpty && found.error == nil { toasts.info(text) } else { toasts.error(text) }
    }
}

func freeCode(_ base: String, _ taken: Set<String>) -> String {
    guard taken.contains(base) else { return base }
    var number = 2
    while taken.contains("\(base)_\(number)") { number += 1 }
    return "\(base)_\(number)"
}
