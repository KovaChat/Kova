import KovaCore
import SwiftUI

enum SearchScope: CaseIterable {
    case room, space, all

    var label: String {
        switch self {
        case .room: "This room"
        case .space: "This space"
        case .all: "All rooms"
        }
    }
}

@MainActor @Observable
final class SearchModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let rooms: RoomsModel
    @ObservationIgnored private let people: PeopleModel
    @ObservationIgnored private let roomId: String
    private(set) var hits: [SearchHit] = []
    private(set) var highlights: [String] = []
    private(set) var more = false
    private(set) var loading = false
    private(set) var problem: String?
    @ObservationIgnored private var request: UInt64 = 0

    init(_ client: Client, _ rooms: RoomsModel, _ people: PeopleModel, roomId: String) {
        self.client = client
        self.rooms = rooms
        self.people = people
        self.roomId = roomId
    }

    func search(_ query: Query, _ scope: SearchScope) {
        stop()
        hits = []
        more = false
        problem = nil
        if query.isEmpty { return }
        var wanted: [String] = []
        if query.rooms.isEmpty {
            wanted = roomsIn(scope)
        } else {
            for name in query.rooms {
                guard let id = named(name) else {
                    problem = "There is no room called \(name)."
                    return
                }
                wanted.append(id)
            }
        }
        request = nextRequestId()
        loading = true
        client.search(
            request: SearchRequest(
                id: request,
                terms: query.terms,
                rooms: wanted,
                senders: query.from.map(userNamed),
                hasImage: query.hasImage,
                hasFile: query.hasFile,
                hasLink: query.hasLink,
                beforeMs: query.before?.startMs(),
                afterMs: query.after?.startMs(daysLater: 1)
            )
        )
    }

    func loadMore() {
        guard more, !loading else { return }
        loading = true
        client.searchMore()
    }

    func stop() {
        guard request != 0 else { return }
        request = 0
        loading = false
        client.stopSearch()
    }

    func loaded(_ id: UInt64, _ answer: SearchAnswer) {
        guard id == request else { return }
        loading = false
        switch answer {
        case .loaded(let page):
            hits += page.hits
            highlights = page.highlights
            more = page.more
        case .failed(let found): problem = found.message
        }
    }

    private var joined: [RoomSummary] { rooms.all.filter { !$0.isSpace && !$0.invited } }

    private func roomsIn(_ scope: SearchScope) -> [String] {
        let ids = joined.map(\.id)
        let space = rooms.spaces.first { $0.id == rooms.view.space }
        switch scope {
        case .room: return [roomId]
        case .space:
            guard let space else { return ids }
            let inside = Set(space.rooms)
            return ids.filter { inside.contains($0) }
        case .all: return ids
        }
    }

    private func named(_ name: String) -> String? {
        joined.first { room in
            let shown = room.directUser.map { people.name($0, room.name) } ?? room.name
            return room.name.caseInsensitiveCompare(name) == .orderedSame
                || shown.caseInsensitiveCompare(name) == .orderedSame
        }?.id
    }

    private func userNamed(_ name: String) -> String {
        if name.contains(":") { return "@\(name)" }
        let server = people.userId.split(separator: ":", maxSplits: 1).dropFirst().first.map(String.init) ?? ""
        return "@\(name):\(server)"
    }
}
