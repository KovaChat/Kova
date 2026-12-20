import KovaCore
import SwiftUI

private let peopleLists: [Membership] = [.invited, .knocking, .banned]

@MainActor @Observable
final class ManageModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let spaceId: String?
    @ObservationIgnored private let later: (@escaping () -> Void) -> Void
    let id: String
    let space: Bool
    let members: MembersModel
    var part: Part?
    private(set) var settings: RoomSettings?
    private(set) var permissions: [SpacePermission] = []
    var report: SpaceReport?
    private(set) var levels: EventLevels?
    private(set) var addresses: Addresses?
    private(set) var access: ServerAccess?
    private(set) var policyServer: String??
    private(set) var ranked: [ServerMember] = []
    private(set) var plain = 0
    private(set) var outcomes: [RoomOutcome] = []
    private(set) var people: [Membership: [ServerMember]] = [:]
    private(set) var known: [String: Membership] = [:]
    @ObservationIgnored private var sent: ServerCommand?

    init(
        _ client: Client,
        id: String,
        space: Bool,
        spaceId: String?,
        later: @escaping (@escaping () -> Void) -> Void
    ) {
        self.client = client
        self.id = id
        self.space = space
        self.spaceId = spaceId
        self.later = later
        members = MembersModel(client, roomId: id)
    }

    var roles: Roles? { members.roles }

    func load() {
        if space { client.loadChannels(spaceId: id) }
        client.server(command: .loadSettings(value: id))
        reloadRoles()
        client.server(command: .loadMemberList(value: id))
        client.room(command: .loadAddresses(value: id))
        client.room(command: .loadServerAccess(value: id))
        if !space { client.room(command: .loadPolicyServer(value: id)) }
        loadPeople()
    }

    func loadPeople() {
        for membership in peopleLists {
            client.server(command: .loadPeople(roomId: id, membership: membership))
        }
    }

    func loadLevels() { client.server(command: .loadEventLevels(value: id)) }

    func changed() {
        client.server(command: .loadSettings(value: id))
        client.server(command: .loadMemberList(value: id))
        reloadRoles()
        loadPeople()
        members.reload()
        if levels != nil { loadLevels() }
    }

    func send(_ command: ServerCommand) {
        sent = command
        client.server(command: command)
    }

    func setLevel(_ userId: String, _ level: Int64) {
        send(.setLevel(roomId: id, userId: userId, level: level))
    }

    func roomChanged() { client.server(command: .loadSettings(value: id)) }

    func spreads() -> [(permission: Permission, spread: Spread)] {
        if space {
            return permissions.compactMap { found in spreadOf(found).map { (found.permission, $0) } }
        }
        return (roles?.permissions ?? []).map { ($0.permission, Spread(highest: $0.level, mixed: false)) }
    }

    func roomsWith(_ permission: Permission) -> Int {
        let levels = permissions.first { $0.permission == permission }?.levels ?? []
        return levels.reduce(0) { $0 + Int($1.count) }
    }

    func handle(_ event: ServerEvent) {
        members.handle(event)
        switch event {
        case .settings(let roomId, let value): if roomId == id { settings = value }
        case .spaceRoles(let spaceId, let value): if spaceId == id { permissions = value }
        case .spaceApplied(let spaceId, let value):
            if spaceId == id {
                report = value
                changed()
            }
        case .eventLevels(let roomId, let value): if roomId == id { levels = value }
        case .people(let roomId, let membership, let value): if roomId == id { people[membership] = value }
        case .members(let roomId, let found, let joined, let first, _):
            if roomId == id { membersLoaded(found, joined: joined, first: first) }
        case .checked(let roomId, let found):
            if roomId == id { for member in found { known[member.userId] = member.membership } }
        case .invited(let roomId, let results):
            if roomId == id {
                outcomes = results
                for result in results where result.problem == nil { known[result.roomId] = .invited }
                loadPeople()
            }
        case .done:
            if !applied(sent) {
                changed()
                later { [weak self] in self?.changed() }
            }
            sent = nil
        case .failed: sent = nil
        case .roles, .memberPage: break
        }
    }

    func handle(_ event: RoomEvent) {
        switch event {
        case .addresses(let roomId, let value): if roomId == id { addresses = value }
        case .serverAccess(let roomId, let value): if roomId == id { access = value }
        case .policyServer(let roomId, let server): if roomId == id { policyServer = .some(server) }
        default: break
        }
    }

    private func applied(_ command: ServerCommand?) -> Bool {
        switch command {
        case .saveSettings(_, let update): settings = settings?.with(update)
        case .setPermission(_, let permission, let level):
            if let roles { members.rolesChanged(roles.with(permission, level)) }
        case .saveCustomRoles(_, let custom):
            if var next = roles {
                next.custom = custom
                members.rolesChanged(next)
            }
        case .setEventLevel(_, let slot, let level): levels = levels?.with(slot, level)
        case .repairLevels: settings?.weakLevels = []
        case .allowCalls: settings?.closedCalls = []
        case .setLevel(_, let userId, let level): levelSet(userId, level)
        case .moderate(_, let userId, _, _):
            for (membership, list) in people { people[membership] = list.filter { $0.userId != userId } }
        default: return false
        }
        return true
    }

    private func levelSet(_ userId: String, _ level: Int64) {
        let found = ranked.first { $0.userId == userId } ?? members.find(userId).map {
            ServerMember(
                userId: $0.userId, name: $0.name, avatar: $0.avatar, powerLevel: $0.powerLevel,
                membership: .joined, reason: nil, changedBy: nil
            )
        }
        guard let person = found else { return }
        let before = ranked.count
        ranked = ranked.with(person, level)
        plain += before - ranked.count
        members.reload()
    }

    private func reloadRoles() {
        client.server(command: .loadRoles(roomId: id, serverId: spaceId))
        if space { client.server(command: .loadSpaceRoles(value: id)) }
    }

    private func membersLoaded(_ found: [ServerMember], joined: UInt32, first: Bool) {
        let rankedNow = found.filter { $0.powerLevel != memberLevel }
        ranked = first ? rankedNow : ranked + rankedNow
        plain = Int(joined) - ranked.count
    }
}
