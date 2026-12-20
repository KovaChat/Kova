import KithCore
import SwiftUI

private let tallEnough: CGFloat = 480

struct RoomsScreen: View {
    let state: AppState
    @State private var height: CGFloat = 0

    var body: some View {
        let view = state.rooms.view
        let actions = makeActions()
        HStack(spacing: 0) {
            Rail(view: view, actions: actions)
            VStack(spacing: 0) {
                SidebarHeader(view: view, actions: actions)
                SidebarList(view: view, actions: actions).frame(maxHeight: .infinity)
                ConnectionLine(connection: view.connection)
                if height >= tallEnough, view.own != nil, !view.loading {
                    NotifyLine(preferences: state.preferences)
                }
                if let own = view.own { UserPanel(own: own, actions: actions) }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Palette.surface.ignoresSafeArea())
        }
        .background(Palette.background.ignoresSafeArea())
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
    }

    private func makeActions() -> RoomsActions {
        let state = state
        return RoomsActions(
            select: { state.rooms.select($0) },
            open: { state.open($0) },
            roomMenu: { state.show(.room($0)) },
            callerMenu: { caller in
                if caller.userId != state.people.userId {
                    state.show(.sound(userId: caller.userId, name: caller.name))
                }
            },
            spaceMenu: {
                if let space = state.rooms.view.space { state.show(.space(space)) }
            },
            categoryMenu: { state.show(.category(id: $0, name: $1)) },
            addSpace: { state.show(.addMenu) },
            switcher: { state.page = .find },
            newMessage: { state.page = .find },
            profile: { state.show(.status) },
            settings: { state.openSettings() }
        )
    }
}

private struct SidebarHeader: View {
    let view: RoomsView
    let actions: RoomsActions

    var body: some View {
        let inSpace = view.space != nil
        Header(view.title, background: Palette.surface, onTitle: inSpace ? actions.spaceMenu : nil) {
            IconButton(Icons.search, "Find a room or person", onClick: actions.switcher)
            if inSpace {
                IconButton(Icons.more, "Space menu", onClick: actions.spaceMenu)
            } else {
                IconButton(Icons.add, "Join a room or message someone", onClick: actions.newMessage)
            }
        }
    }
}

private struct SidebarList: View {
    let view: RoomsView
    let actions: RoomsActions

    var body: some View {
        let rows = view.navigation.sidebar
        if view.loading {
            MessageSkeleton().frame(maxHeight: .infinity, alignment: .top)
        } else if rows.isEmpty {
            Note(view.space == nil ? "No rooms or direct messages yet." : "No rooms here yet.")
                .padding(Sizes.fieldPadding)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if view.navigation.joinHint { Note("Tap a room to join it.") }
                    ForEach(rows, id: \.key) { row in
                        SidebarItem(row: row, view: view, actions: actions)
                    }
                }
                .padding(.vertical, Sizes.gap)
            }
            .id(view.place)
        }
    }
}

struct ConnectionLine: View {
    let connection: Connection

    var body: some View {
        if let text {
            Separator()
            HStack(spacing: Sizes.gap) {
                Glyph(Icons.alertCircle, size: Sizes.avatarSmall, color: Palette.idle)
                Line(text, style: .label, color: Palette.idle)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Sizes.fieldPadding)
            .padding(.vertical, Sizes.gap)
            .accessibilityElement(children: .combine)
        }
    }

    private var text: String? {
        switch connection {
        case .online, .locked: nil
        case .offline: "No connection, trying again"
        case .failing: "Your homeserver is not answering"
        }
    }
}

private struct UserPanel: View {
    let own: OwnPerson
    let actions: RoomsActions

    var body: some View {
        HStack(spacing: 0) {
            HStack(spacing: Sizes.fieldPadding) {
                Avatar(
                    own.userId,
                    own.avatar,
                    size: Sizes.avatarTimeline,
                    presence: presenceColor(own.presence),
                    around: Palette.field
                )
                VStack(alignment: .leading, spacing: 0) {
                    Line(own.name, style: .strong)
                    Line(ownStatus(own), style: .small)
                }
            }
            .padding(.horizontal, Sizes.fieldPadding)
            .frame(maxWidth: .infinity, minHeight: Sizes.header, alignment: .leading)
            .pressable(action: actions.profile)
            .accessibilityElement(children: .combine)
            .accessibilityHint("Change your status, profile or account")
            .accessibilityAddTraits(.isButton)
            IconButton(Icons.settings, "Settings", onClick: actions.settings)
        }
        .padding(.trailing, Sizes.gap / 2)
        .frame(minHeight: Sizes.header)
        .background(Palette.field.ignoresSafeArea(edges: .bottom))
    }
}
