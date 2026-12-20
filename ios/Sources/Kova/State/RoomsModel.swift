import KovaCore
import SwiftUI

@MainActor @Observable
final class RoomsModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let people: PeopleModel
    @ObservationIgnored private let preferences: Preferences
    private(set) var view = RoomsView(loading: true)
    private(set) var all: [RoomSummary] = []
    @ObservationIgnored private var followed: FollowedList<RoomSummary>
    private(set) var spaces: [SpaceSummary] = []
    @ObservationIgnored private var channels: [String: [Channel]] = [:]
    @ObservationIgnored private var spaceNames: [String: String?] = [:]
    @ObservationIgnored private var namesAsked: Set<String> = []
    @ObservationIgnored private var muted: Set<String> = []
    @ObservationIgnored private var offers: Set<String> = []
    @ObservationIgnored private var building: Task<Void, Never>?
    @ObservationIgnored private var stale = false

    init(_ client: Client, _ people: PeopleModel, _ preferences: Preferences) {
        self.client = client
        self.people = people
        self.preferences = preferences
        followed = FollowedList { client.listBroken(list: .rooms) }
    }

    func close() { building?.cancel() }

    func refresh() {
        stale = true
        guard building == nil else { return }
        building = Task {
            while stale, !Task.isCancelled {
                stale = false
                await rebuild()
            }
            building = nil
        }
    }

    func isMuted(_ id: String) -> Bool { muted.contains(id) }

    func direct(with userId: String) -> RoomSummary? { all.first { $0.partner == userId && !$0.invited } }

    func offersChanged(_ people: Set<String>) {
        guard people != offers else { return }
        offers = people
        refresh()
    }

    func channelsOf(_ spaceId: String) -> [Channel] { channels[spaceId] ?? [] }

    func room(_ id: String) -> RoomSummary? { all.first { $0.id == id } }

    func roomsChanged(_ changes: [RoomChange]) {
        guard followed.apply(changes.map { ListChange($0) }) else { return }
        all = followed.items
        refresh()
    }

    func loaded() { view.loading = false }

    func spacesChanged(_ found: [SpaceSummary]) {
        spaces = found
        if let space = view.space, !found.contains(where: { $0.id == space }) { view.place = .direct }
        refresh()
    }

    func channelsChanged(_ spaceId: String, _ found: [Channel]) {
        channels[spaceId] = found
        refresh()
    }

    func rulesChanged(_ rules: NotificationRules) {
        muted = Set(rules.rooms.filter { $0.value == .mute }.keys).union(rules.mutedUntil.keys)
        refresh()
    }

    func spaceNamed(_ id: String, _ name: String?) {
        spaceNames[id] = .some(name)
        refresh()
    }

    func update(_ change: (inout RoomsView) -> Void) { change(&view) }

    func select(_ place: RailPlace) {
        guard place != view.place else { return }
        view.place = place
        if let space = place.space { client.loadChannels(spaceId: space) }
        refresh()
    }

    func join(_ id: String) {
        view.joining.insert(id)
        client.changeMembership(change: .join(value: id))
    }

    func joinAddress(_ address: String) {
        view.joining.insert(address)
        client.changeMembership(change: .joinAddress(value: address))
    }

    func find(_ address: String) -> String? {
        all.first { $0.id == address || $0.address == address }?.id
            ?? spaces.first { $0.id == address }?.id
    }

    func previewed(_ address: String, _ preview: RoomPreview) {
        guard view.joining.contains(address), preview.isSpace else { return }
        view.arriving.removeAll { $0.address == address }
        view.arriving.append(Arriving(address: address, name: preview.name, avatar: preview.avatar))
    }

    func joinFinished(_ ids: Set<String>) {
        view.joining.subtract(ids)
        view.arriving.removeAll { ids.contains($0.address) }
        if let space = view.space { client.loadChannels(spaceId: space) }
    }

    private func rebuild() async {
        let place = view.place
        let input = NavigationInput(
            rooms: all,
            spaces: spaces,
            channels: place.space.flatMap { channels[$0] } ?? [],
            place: place,
            showUnjoined: preferences.now.showUnjoinedRooms,
            hideMuted: preferences.now.hideMutedRooms,
            muted: muted,
            offers: offers,
            userId: people.userId,
            spaceNames: spaceNames
        )
        let built = await Task.detached(priority: .userInitiated) { navigation(input) }.value
        if view.place == place, view.navigation != built { view.navigation = built }
        if view.place == .rooms, !built.rail.contains(where: { $0.place == .rooms }) { select(.direct) }
        for unnamed in built.unnamed where namesAsked.insert(unnamed.id).inserted {
            client.explore(command: .spaceName(id: unnamed.id, via: unnamed.via))
        }
        people.watch("rooms", Set(all.compactMap(\.directUser)))
    }
}
