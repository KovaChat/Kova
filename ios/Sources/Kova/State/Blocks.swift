import KovaCore
import SwiftUI

@MainActor @Observable
final class Blocks {
    private final class Known {
        let lists: BlockLists
        var people: [String: String?] = [:]
        var rooms: [String: String?] = [:]

        init(_ lists: BlockLists) { self.lists = lists }
    }

    private var known: Known?
    private(set) var shown: Set<String> = []

    func changed(_ policies: Policies) {
        known = policies.rules.isEmpty ? nil : Known(BlockLists(policies: policies))
    }

    func person(_ userId: String) -> String? {
        guard let known else { return nil }
        if let found = known.people[userId] { return found }
        let reason = known.lists.blockedUser(userId: userId)
        known.people[userId] = .some(reason)
        return reason
    }

    func room(_ roomId: String) -> String? {
        guard let known else { return nil }
        if let found = known.rooms[roomId] { return found }
        let reason = known.lists.blockedRoom(roomId: roomId)
        known.rooms[roomId] = .some(reason)
        return reason
    }

    func show(_ messages: [String]) { shown.formUnion(messages) }
}
