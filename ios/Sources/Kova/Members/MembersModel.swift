import KovaCore
import SwiftUI

let memberPage = 50
private let keptPages = 8
private let suggested: UInt32 = 20

@MainActor private var lastRequestId: UInt64 = 0

@MainActor
func nextRequestId() -> UInt64 {
    lastRequestId += 1
    return lastRequestId
}

@MainActor @Observable
final class MembersModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let roomId: String
    private(set) var listing: MemberListing?
    private(set) var roles: Roles?
    private(set) var others = 0
    private(set) var pages: [Int: [Member]] = [:]
    private(set) var suggestions = 0
    @ObservationIgnored private var suggestedMembers: [Member] = []
    @ObservationIgnored private var suggestableMembers: [Member]?
    @ObservationIgnored private var suggestionId: UInt64 = 0
    @ObservationIgnored private var suggestionQuery: String?
    @ObservationIgnored private var asked: [UInt64: Int] = [:]
    @ObservationIgnored private var query = ""
    @ObservationIgnored private var also: [String] = []

    init(_ client: Client, roomId: String) {
        self.client = client
        self.roomId = roomId
    }

    var large: Bool {
        guard let listing else { return false }
        return listing.total > UInt64(listing.members.count)
    }

    func loaded(_ found: MemberListing) {
        listing = found
        suggestableMembers = nil
        if query.isEmpty {
            others = max(Int(clamping: found.total) - found.members.count, 0)
        }
    }

    func open(_ spaceId: String?) {
        if roles == nil { client.server(command: .loadRoles(roomId: roomId, serverId: spaceId)) }
    }

    func search(_ text: String, _ nicknames: [String: String]) {
        let wanted = text.trimmed.lowercased()
        guard wanted != query else { return }
        query = wanted
        also = wanted.isEmpty ? [] : nicknames.filter { $0.value.lowercased().contains(wanted) }.map(\.key)
        pages = [:]
        asked = [:]
        if large { ask(0) }
    }

    func reload() {
        pages = [:]
        asked = [:]
        ask(0)
    }

    func suggestable() -> [Member] {
        if let suggestableMembers { return suggestableMembers }
        var seen = Set<String>()
        let found = ((listing?.members ?? []) + suggestedMembers).filter { seen.insert($0.userId).inserted }
        suggestableMembers = found
        return found
    }

    func suggest(_ text: String, _ nicknames: [String: String]) {
        guard large, text != suggestionQuery else { return }
        suggestionQuery = text
        suggestionId = nextRequestId()
        let named = nicknames.filter { $0.value.lowercased().contains(text) }.map(\.key)
        client.server(
            command: .findMembers(
                id: suggestionId, roomId: roomId, search: text, also: named, offset: 0, limit: suggested
            )
        )
    }

    func show(_ position: Int) {
        let page = position / memberPage
        if pages[page] == nil, !asked.values.contains(page) { ask(page) }
        if pages.count > keptPages {
            for far in pages.keys where abs(far - page) >= keptPages / 2 { pages[far] = nil }
        }
    }

    func handle(_ event: ServerEvent) {
        switch event {
        case .roles(let id, let found): if id == roomId { roles = found }
        case .memberPage(let id, _, let total, let members):
            if id == suggestionId {
                suggestedMembers = members.map(member)
                suggestableMembers = nil
                suggestions += 1
            } else if let page = asked.removeValue(forKey: id) {
                others = Int(total)
                pages[page] = members.map(member)
            }
        default: break
        }
    }

    func find(_ userId: String) -> Member? {
        listing?.members.first { $0.userId == userId }
            ?? pages.values.lazy.compactMap { $0.first { $0.userId == userId } }.first
    }

    func rolesChanged(_ next: Roles) { roles = next }

    func roleName(_ level: Int64) -> String { Kova.roleName(level, roles) }

    private func ask(_ page: Int) {
        let id = nextRequestId()
        asked[id] = page
        client.server(
            command: .findMembers(
                id: id,
                roomId: roomId,
                search: query,
                also: also,
                offset: UInt32(page * memberPage),
                limit: UInt32(memberPage)
            )
        )
    }

    private func member(_ found: ServerMember) -> Member {
        Member(
            userId: found.userId,
            name: found.name,
            avatar: found.avatar,
            powerLevel: found.powerLevel,
            canKick: listing?.canKickOthers == true,
            canBan: listing?.canBanOthers == true
        )
    }
}
