import KovaCore
import SwiftUI

private let searchDelay = Duration.milliseconds(350)
private let loadAhead = 6

private struct ExploreQuery: Equatable {
    let text: String
    let server: String?
    let spacesOnly: Bool
    let network: String?
}

struct ExplorePage: View {
    let state: AppState
    let onBack: () -> Void
    @State private var search = ""
    @State private var server = ""
    @State private var spacesOnly = false
    @State private var inside: PublicRoom?
    @State private var network: Network?

    var body: some View {
        let directory = state.directory
        let typedServer = server.trimmingCharacters(in: .whitespacesAndNewlines)
        let wantedServer = typedServer.isEmpty ? nil : typedServer
        let query = ExploreQuery(
            text: search.trimmingCharacters(in: .whitespacesAndNewlines),
            server: wantedServer,
            spacesOnly: spacesOnly,
            network: network?.directoryId
        )
        Group {
            if let inside {
                SpacePreview(state: state, space: inside, server: wantedServer) { self.inside = nil }
            } else {
                ListPane("Explore", onBack: onBack, top: { filters(directory) }) {
                    ForEach(Array(directory.rooms.enumerated()), id: \.element.id) { index, room in
                        PublicRow(state: state, room: room, server: wantedServer) {
                            directory.look(room.id)
                            inside = room
                        }
                        .onAppear {
                            if index >= directory.rooms.count - loadAhead { directory.loadMore() }
                        }
                    }
                    if directory.loading {
                        Spinner().padding(Sizes.padding)
                    } else if let problem = directory.problem {
                        Note(problem, color: Palette.error)
                    } else if directory.rooms.isEmpty {
                        Note("No public rooms or spaces match.")
                    }
                }
            }
        }
        .task { state.client.explore(command: .loadNetworks) }
        .task(id: query) {
            try? await Task.sleep(for: searchDelay)
            guard !Task.isCancelled else { return }
            directory.search(query.text, server: query.server, spacesOnly: query.spacesOnly, network: query.network)
        }
    }

    private func filters(_ directory: Directory) -> some View {
        VStack(alignment: .leading, spacing: Sizes.gap) {
            Field(text: $search, "Search rooms and spaces", keyboard: .search, icon: Icons.search)
            Field(text: $server, "Homeserver, like matrix.org", keyboard: .url)
            SwitchRow("Spaces only", on: spacesOnly) { spacesOnly = $0 }
            let networks = directory.networks
            if !networks.isEmpty {
                let chosen = network.flatMap { networks.firstIndex(of: $0) }.map { $0 + 1 } ?? 0
                ChoiceBar(labels: ["Matrix"] + networks.map(\.name), selected: chosen) { index in
                    network = networks.indices.contains(index - 1) ? networks[index - 1] : nil
                }
            }
            if let network {
                NetworkSearch(state: state, network: network, onDone: onBack).id(network)
            }
        }
        .padding(Sizes.fieldPadding)
    }
}

private struct SpacePreview: View {
    let state: AppState
    let space: PublicRoom
    let server: String?
    let onBack: () -> Void

    var body: some View {
        let rooms = state.directory.inside
        ListPane(
            space.name,
            detail: members(space),
            onBack: onBack,
            actions: { JoinControl(state: state, room: space, server: server) }
        ) {
            if !space.topic.isEmpty { Note(space.topic) }
            if let rooms {
                if rooms.isEmpty {
                    Note("This space has no rooms you can see.")
                } else {
                    ForEach(rooms, id: \.id) { room in
                        PublicRow(state: state, room: room, server: server) {}
                    }
                }
            } else {
                Spinner().padding(Sizes.padding)
            }
        }
    }
}

private func members(_ room: PublicRoom) -> String {
    let count = room.members == 1 ? "1 member" : "\(room.members.formatted()) members"
    return room.isSpace ? "Space, \(count)" : count
}

private struct PublicRow: View {
    let state: AppState
    let room: PublicRoom
    let server: String?
    let onLook: () -> Void

    var body: some View {
        ListRow(
            room.name,
            detail: [members(room), room.topic].filter { !$0.isEmpty }.joined(separator: ". "),
            detailLines: 2,
            onClick: room.isSpace ? onLook : nil,
            leading: {
                if room.isSpace {
                    SpaceTile(name: room.name, media: room.avatar, open: false)
                } else {
                    Avatar(room.id, room.avatar, size: Sizes.avatarRail)
                }
            },
            trailing: { JoinControl(state: state, room: room, server: server) }
        )
    }
}

private struct JoinControl: View {
    let state: AppState
    let room: PublicRoom
    let server: String?

    var body: some View {
        let address = joinAddress(room, server: server)
        if state.rooms.find(room.id) != nil {
            Line("Joined", style: .label, color: Palette.muted)
        } else if state.rooms.view.joining.contains(address) {
            Line("Joining", style: .label, color: Palette.muted)
        } else {
            KovaButton("Join") { state.rooms.joinAddress(address) }
        }
    }
}
