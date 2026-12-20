import KovaCore
import SwiftUI

private let searchDelay = Duration.milliseconds(250)
private let shortestSearch = 2

private struct Findable: Equatable {
    let rooms: [RoomSummary]
    let spaces: [SpaceSummary]
    let known: [Person]
    let nicknames: [String: String]
    let typed: String
}

struct FindPage: View {
    let state: AppState
    let onBack: () -> Void
    @State private var input = ""
    @State private var request: UInt64 = 0
    @State private var found: [Found] = []

    var body: some View {
        let typed = input.trimmingCharacters(in: .whitespacesAndNewlines)
        let address = looksLikeAddress(typed)
        let wanted = Findable(
            rooms: state.rooms.all,
            spaces: state.rooms.spaces,
            known: state.directory.known + state.directory.found(request),
            nicknames: state.people.nicknames,
            typed: typed
        )
        ListPane("Find a room or person", onBack: onBack, top: {
            Field(
                text: $input,
                "Where would you like to go?",
                keyboard: .search,
                icon: Icons.search,
                focused: true
            )
            .padding(Sizes.fieldPadding)
        }) {
            if address {
                ListRow(
                    typed.hasPrefix("@") ? "Message \(typed)" : "Look at \(typed)",
                    onClick: { goTo(typed) },
                    leading: { Glyph(Icons.logIn) }
                )
            }
            ForEach(found, id: \.key) { entry in
                ListRow(
                    entry.title,
                    detail: entry.detail,
                    onClick: {
                        onBack()
                        open(entry)
                    },
                    leading: { FoundIcon(entry: entry, people: state.people) },
                    trailing: {
                        if !entry.unread.isEmpty { Line(entry.unread, style: .small, color: Palette.text) }
                    }
                )
            }
            if found.isEmpty && !address { Note("Nothing matches. Try another name.") }
        }
        .task { state.client.loadPeople() }
        .task(id: typed) {
            try? await Task.sleep(for: searchDelay)
            guard !Task.isCancelled else { return }
            let term = String(typed.drop { $0 == "@" || $0 == "#" || $0 == "*" })
            if term.count >= shortestSearch {
                request = nextRequestId()
                state.client.explore(command: .people(id: request, term: term))
            }
        }
        .task(id: wanted) {
            let shown = await Task.detached(priority: .userInitiated) {
                find(findable(wanted.rooms, wanted.spaces, wanted.known, wanted.nicknames), wanted.typed)
            }.value
            if !Task.isCancelled { found = shown }
        }
    }

    private func goTo(_ typed: String) {
        if typed.hasPrefix("@") && state.join(typed) {
            onBack()
        } else if state.lookAt(typed) {
            onBack()
        } else {
            state.toasts.error("Nobody was found. Enter a room address like #matrix:matrix.org, a matrix.to link, or a person like @name:matrix.org.")
        }
    }

    private func open(_ entry: Found) {
        switch entry.kind {
        case .space: state.rooms.select(.space(entry.id))
        case .person: state.join(entry.id)
        case .room, .direct: state.openRoom(entry.id)
        }
    }
}

private func looksLikeAddress(_ typed: String) -> Bool {
    let sigil = typed.hasPrefix("#") || typed.hasPrefix("@") || typed.hasPrefix("!")
    return sigil && typed.contains(":") || typed.contains("matrix.to/") || typed.hasPrefix("matrix:")
}

private extension Found {
    var key: String { "\(kind) \(id)" }
}

private struct FoundIcon: View {
    let entry: Found
    let people: PeopleModel

    var body: some View {
        switch entry.kind {
        case .room: Glyph(Icons.channel)
        case .space: SpaceTile(name: entry.title, media: entry.avatar, open: false)
        case .direct, .person:
            Avatar(
                entry.seed,
                entry.avatar,
                size: Sizes.avatarTimeline,
                presence: presenceColor(people.presence[entry.seed]?.presence),
                around: Palette.surface
            )
        }
    }
}
