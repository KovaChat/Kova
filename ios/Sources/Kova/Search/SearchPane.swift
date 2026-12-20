import KovaCore
import SwiftUI

private let searchDelay = Duration.milliseconds(350)
private let loadAhead = 5

private struct Wanted: Equatable {
    let query: Query
    let scope: SearchScope
}

struct SearchPane: View {
    let state: AppState
    let chat: ChatModel
    let model: SearchModel
    @State private var input = ""
    @State private var scope = SearchScope.room
    @State private var kinds: Set<String> = []

    private var query: Query {
        var parsed = parseQuery(input)
        parsed.hasImage = parsed.hasImage || kinds.contains("image")
        parsed.hasFile = parsed.hasFile || kinds.contains("file")
        parsed.hasLink = parsed.hasLink || kinds.contains("link")
        return parsed
    }

    var body: some View {
        let query = query
        let scopes: [SearchScope] = state.rooms.view.space == nil ? [.room, .all] : SearchScope.allCases
        ListPane("Search", onBack: { chat.closeSide() }, top: {
            VStack(spacing: Sizes.gap) {
                HStack(spacing: 0) {
                    Field(text: $input, "Search", keyboard: .search, icon: Icons.search, focused: true)
                    kindButton(Icons.image, "Images", "image")
                    kindButton(Icons.file, "Files", "file")
                    kindButton(Icons.link, "Links", "link")
                }
                ChoiceBar(labels: scopes.map(\.label), selected: scopes.firstIndex(of: scope) ?? 0) {
                    scope = scopes[$0]
                }
            }
            .padding(Sizes.fieldPadding)
        }, content: {
            ForEach(Array(model.hits.enumerated()), id: \.element.key) { index, hit in
                MessageEntry(
                    senderId: hit.senderId,
                    senderName: hit.senderName,
                    avatar: hit.senderAvatar,
                    time: state.clock.moment(hit.timestampMs),
                    text: highlighted(hit.text, model.highlights),
                    place: place(hit),
                    onClick: { state.jumpTo(hit.roomId, hit.eventId) }
                )
                .task(id: model.hits.count) {
                    if index >= model.hits.count - loadAhead { model.loadMore() }
                }
            }
            End(model: model, query: query)
        })
        .task(id: Wanted(query: query, scope: scope)) {
            try? await Task.sleep(for: searchDelay)
            if !Task.isCancelled { model.search(query, scope) }
        }
        .onDisappear { model.stop() }
    }

    private func place(_ hit: SearchHit) -> String? {
        hit.roomId == chat.room.id ? nil : state.rooms.room(hit.roomId)?.name
    }

    private func kindButton(_ icon: Icon, _ label: String, _ kind: String) -> some View {
        IconButton(icon, label, selected: kinds.contains(kind)) {
            if kinds.contains(kind) { kinds.remove(kind) } else { kinds.insert(kind) }
        }
    }
}

private struct End: View {
    let model: SearchModel
    let query: Query

    var body: some View {
        if let problem = model.problem {
            Note(problem, color: Palette.error)
        } else if query.isEmpty {
            Note("You can also type from:name, in:room, before:2026-12-01 or after:2026-11-01.")
        } else if model.loading {
            Spinner().padding(Sizes.padding)
        } else if model.hits.isEmpty && model.more {
            Note("Nothing in the newest messages. Older ones are not searched yet.")
            KovaButton("Keep looking") { model.loadMore() }.padding(Sizes.fieldPadding)
        } else if model.hits.isEmpty {
            Note("No messages match. Try other words or fewer filters.")
        }
    }
}

func highlighted(_ text: String, _ words: [String]) -> AttributedString {
    var shown = AttributedString(text)
    for word in words where !word.isEmpty {
        var from = text.startIndex
        while let found = text.range(of: word, options: .caseInsensitive, range: from..<text.endIndex) {
            if let start = AttributedString.Index(found.lowerBound, within: shown),
               let end = AttributedString.Index(found.upperBound, within: shown) {
                shown[start..<end].foregroundColor = Palette.textBright
                shown[start..<end].backgroundColor = Palette.selected
            }
            from = found.upperBound
        }
    }
    return shown
}

private extension SearchHit {
    var key: String { roomId + eventId }
}
