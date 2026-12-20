import KovaCore
import SwiftUI

private let pageSize: UInt32 = 50

enum GifView: CaseIterable {
    case favorites, recent, search

    var label: String {
        switch self {
        case .favorites: "Favorites"
        case .recent: "Recent"
        case .search: "Klipy"
        }
    }

    var hint: String {
        switch self {
        case .favorites: "Search favorites by link or tag"
        case .recent: "Search recent GIFs by link or tag"
        case .search: "Search KLIPY"
        }
    }
}

struct ChatGif {
    let url: String
    let add: GifCommand
}

func gifOf(_ image: CoreImage) -> ChatGif {
    ChatGif(
        url: image.media.key,
        add: .favoriteMedia(media: image.media, width: image.width ?? 0, height: image.height ?? 0)
    )
}

func gifIn(_ message: Message, _ linked: Gif?) -> ChatGif? {
    guard message.id.sent, message.media != .hidden else { return nil }
    if case .image(let image) = message.body { return gifOf(image) }
    return linked.map { ChatGif(url: $0.url, add: .setFavorite(gifs: [$0], favorite: true)) }
}

@MainActor @Observable
final class GifModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let toasts: Toasts
    private(set) var library: GifLibrary?
    private(set) var found: [Gif] = []
    private(set) var loading = false
    private(set) var importing: String?
    private(set) var error: String?
    private(set) var categories: [KlipyCategory] = []
    private(set) var suggestions: [String] = []
    @ObservationIgnored let previews: Pictures
    @ObservationIgnored private var added: String?
    @ObservationIgnored private var query: String?
    @ObservationIgnored private var page: UInt32 = 0
    @ObservationIgnored private var hasNext = false
    @ObservationIgnored private var request: UInt64 = 0
    @ObservationIgnored private var suggestionRequest: UInt64 = 0

    init(_ client: Client, _ toasts: Toasts) {
        self.client = client
        self.toasts = toasts
        previews = Pictures { media, _ in client.gifs(command: .loadPreview(value: media.key)) }
    }

    func handle(_ event: GifEvent) {
        switch event {
        case .library(let value):
            library = value
            confirmAdded(value)
        case .klipy(let id, let loaded, let result): if id == request { pageLoaded(loaded, result) }
        case .categories(let value): categories = value
        case .suggestions(let id, let value): if id == suggestionRequest { suggestions = value }
        case .preview(let src, let bytes): previews.finished(src, false, bytes)
        case .importProgress(let done, let total): importing = "Importing \(done) of \(total)."
        case .imported(let answer):
            importing = nil
            switch answer {
            case .loaded(let report): toasts.info(importSummary(report))
            case .failed(let problem): toasts.error(problem.message)
            }
        case .embed: break
        }
    }

    func shown(_ view: GifView, _ query: String, _ tag: UInt16?) -> [Gif] {
        switch view {
        case .favorites:
            library?.filter(collection: .favorites, query: query, tag: tag, untagged: false) ?? []
        case .recent: library?.filter(collection: .recent, query: query, tag: tag, untagged: false) ?? []
        case .search: found
        }
    }

    func search(_ text: String) {
        let wanted = text.trimmed
        guard wanted != query else { return }
        if categories.isEmpty { client.gifs(command: .klipyCategories) }
        query = wanted
        suggestions = []
        fetch(1)
        if !wanted.isEmpty {
            suggestionRequest = nextRequestId()
            client.gifs(command: .klipySuggestions(id: suggestionRequest, query: wanted))
        }
    }

    func loadMore() {
        if !loading, hasNext, error == nil { fetch(page + 1) }
    }

    func send(_ gif: Gif, _ view: GifView, threadId: String?) {
        client.gifs(command: .send(gif: gif, query: view == .search ? query ?? "" : "", threadId: threadId))
    }

    func random(_ tag: String) -> Gif? {
        guard let known = library else { return nil }
        let wanted = tag.trimmed
        var chosen: UInt16?
        if !wanted.isEmpty {
            guard let index = known.tags().firstIndex(where: {
                $0.caseInsensitiveCompare(wanted) == .orderedSame
            }) else { return nil }
            chosen = UInt16(clamping: index)
        }
        return known.filter(collection: .favorites, query: "", tag: chosen, untagged: false).randomElement()
    }

    func importLibrary(_ path: String) {
        importing = "Importing GIFs."
        client.gifs(command: .import(value: path))
    }

    func command(_ command: GifCommand) { client.gifs(command: command) }

    func isFavorite(_ url: String) -> Bool { library?.favorite(url: url) != nil }

    func setFavorite(_ gif: Gif, _ on: Bool) { client.gifs(command: .setFavorite(gifs: [gif], favorite: on)) }

    func toggleFavorite(_ gif: ChatGif) {
        if let known = library?.favorite(url: gif.url) {
            setFavorite(known.gif, false)
        } else {
            added = gif.url
            client.gifs(command: gif.add)
        }
    }

    private func confirmAdded(_ library: GifLibrary) {
        guard let url = added, let favorite = library.favorite(url: url) else { return }
        added = nil
        toasts.info(
            favorite.gif.encrypted?.synced == false
                ? "Favorite on this device only. It is gone when you log out."
                : "Added to favorites."
        )
    }

    private func fetch(_ wanted: UInt32) {
        request = nextRequestId()
        loading = true
        error = nil
        client.gifs(command: .klipy(id: request, query: query ?? "", page: wanted, perPage: pageSize))
    }

    private func pageLoaded(_ loaded: UInt32, _ answer: KlipyAnswer) {
        loading = false
        switch answer {
        case .loaded(let value):
            found = loaded == 1 ? value.gifs : found + value.gifs
            page = loaded
            hasNext = value.hasNext
        case .failed(let problem):
            if loaded == 1 { found = [] }
            hasNext = false
            error = problem.message
        }
    }
}

func importSummary(_ report: ImportReport) -> String {
    let failed = report.failures.reduce(0) { $0 + $1.count }
    let reasons = report.failures.map { "\($0.count) \(reason($0.failure))" }.joined(separator: ", ")
    return [
        "Imported \(report.imported) GIFs and \(report.tags) tags, skipped \(report.skipped) duplicates.",
        report.uploaded > 0 ? "Uploaded \(report.uploaded) GIFs to your homeserver." : nil,
        failed > 0 ? "\(failed) failed: \(reasons)." : nil,
    ].compactMap(\.self).joined(separator: " ")
}

private func reason(_ failure: ImportFailure) -> String {
    switch failure {
    case .unreachable: "could not be reached"
    case .notAnImage: "were not images"
    case .upload: "could not be uploaded"
    }
}
