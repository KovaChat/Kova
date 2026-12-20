import KovaCore
import SwiftUI

@MainActor @Observable
final class PeopleModel {
    @ObservationIgnored private let client: Client
    let userId: String
    private(set) var presence: [String: PresenceInfo] = [:]
    var nicknames: [String: String] = [:]
    var ignored: Set<String> = []
    private(set) var card: UserCard?
    var support: ProfileSupport?
    var own: OwnProfile?
    @ObservationIgnored private var watched: [String: Set<String>] = [:]

    init(_ client: Client, userId: String) {
        self.client = client
        self.userId = userId
    }

    func presenceChanged(_ people: [UserPresence]) {
        for person in people { presence[person.userId] = person.presence }
    }

    func watch(_ place: String, _ people: Set<String>) {
        guard watched[place, default: []] != people else { return }
        watched[place] = people
        let everyone = watched.values.reduce(into: Set<String>()) { $0.formUnion($1) }
        client.profile(command: .watchPresence(value: everyone.sorted()))
    }

    func openCard(_ userId: String, roomId: String?, spaceId: String?) {
        card = nil
        client.profile(command: .loadCard(userId: userId, roomId: roomId, serverId: spaceId))
    }

    func cardLoaded(_ loaded: UserCard) { card = loaded }

    func name(_ userId: String, _ given: String) -> String { nicknames[userId] ?? given }
}
