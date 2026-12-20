import KovaCore
import SwiftUI

@MainActor @Observable
final class Directory {
    @ObservationIgnored private let client: Client
    var known: [Person] = []
    private(set) var rooms: [PublicRoom] = []
    private(set) var loading = false
    private(set) var problem: String?
    private(set) var inside: [PublicRoom]?
    private(set) var ignored: [Person] = []
    private(set) var networks: [Network] = []
    private(set) var onNetwork: FoundAnswer?
    private(set) var searchingNetwork = false
    private var people: (id: UInt64, found: [Person]) = (0, [])
    @ObservationIgnored private var networkRequest: UInt64 = 0
    @ObservationIgnored private var query: DirectoryQuery?
    @ObservationIgnored private var request: UInt64 = 0
    @ObservationIgnored private var next: String?
    @ObservationIgnored private var space: String?

    init(_ client: Client) { self.client = client }

    func found(_ id: UInt64) -> [Person] { people.id == id ? people.found : [] }

    func search(_ text: String, server: String?, spacesOnly: Bool, network: String?) {
        let wanted = DirectoryQuery(server: server, search: text, spacesOnly: spacesOnly, since: nil, network: network)
        query = wanted
        rooms = []
        ask(wanted)
    }

    func findOnNetwork(_ id: UInt64) {
        networkRequest = id
        onNetwork = nil
        searchingNetwork = true
    }

    func loadMore() {
        guard let since = next, var current = query, !loading else { return }
        current.since = since
        ask(current)
    }

    func look(_ spaceId: String) {
        space = spaceId
        inside = nil
        client.explore(command: .preview(value: spaceId))
    }

    func handle(_ event: ExploreEvent) {
        switch event {
        case .page(let id, let page): if id == request { pageLoaded(page) }
        case .people(let id, let answer):
            if case .loaded(let value) = answer { people = (id, value) } else { people = (id, []) }
        case .preview(let spaceId, let answer):
            if spaceId == space {
                if case .loaded(let value) = answer { inside = value } else { inside = [] }
            }
        case .networks(let answer):
            if case .loaded(let value) = answer { networks = value } else { networks = [] }
        case .foundOnNetwork(let id, let found):
            if id == networkRequest {
                searchingNetwork = false
                onNetwork = found
            }
        case .ignored(let value): ignored = value
        case .spaceName: break
        }
    }

    private func ask(_ wanted: DirectoryQuery) {
        request = nextRequestId()
        loading = true
        problem = nil
        client.explore(command: .search(id: request, query: wanted))
    }

    private func pageLoaded(_ page: DirectoryAnswer) {
        loading = false
        switch page {
        case .loaded(let value):
            rooms = (rooms + value.rooms).distinct(by: \.id)
            next = value.next
        case .failed(let failure):
            next = nil
            problem = query?.server.map { "Couldn't load rooms from \($0). Check the name and try again." }
                ?? failure.reason
                ?? "Couldn't load the room directory. Try again in a moment."
        }
    }
}

func joinAddress(_ room: PublicRoom, server: String?) -> String {
    if let alias = room.alias { return alias }
    let via = server ?? room.id.firstIndex(of: ":").map { String(room.id[room.id.index(after: $0)...]) } ?? ""
    return via.isEmpty ? room.id : "https://matrix.to/#/\(room.id)?via=\(via)"
}

extension Array {
    func distinct<Key: Hashable>(by key: (Element) -> Key) -> [Element] {
        var seen = Set<Key>()
        return filter { seen.insert(key($0)).inserted }
    }
}
