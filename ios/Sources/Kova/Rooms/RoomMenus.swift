import KovaCore
import SwiftUI

struct MenuDivider: View {
    var body: some View { Separator().padding(.vertical, Sizes.gap / 2) }
}

struct RoomMenu: View {
    private enum Step { case notify, previews, move }

    let state: AppState
    let row: RoomRow
    let onClosed: () -> Void
    @State private var step: Step?

    var body: some View {
        Sheet(title: title, onBack: step == nil ? nil : { step = nil }, onClosed: onClosed) { sheet in
            switch step {
            case .notify: NotifyRows(state: state, id: row.id, space: false, sheet: sheet)
            case .previews: PreviewRows(state: state, id: row.id, sheet: sheet)
            case .move:
                if let space = state.rooms.view.space { CategoryRows(state: state, spaceId: space, id: row.id, sheet: sheet) }
            case nil: choices(sheet)
            }
        }
    }

    private var title: String {
        switch step {
        case .notify: "Notifications"
        case .previews: picturesAndVideos
        case .move: "Move to category"
        case nil: row.name
        }
    }

    @ViewBuilder private func choices(_ sheet: SheetScope) -> some View {
        let client = state.client
        let id = row.id
        let space = state.rooms.view.space
        let summary = state.rooms.room(id)
        Group {
            if row.unread || row.mentions > 0 {
                MenuRow(Icons.checkAll, "Mark as read") {
                    sheet.close {
                        client.changeMembership(change: .markRead(value: [id]))
                        if let partner = summary?.partner { state.transfersSeen(partner) }
                    }
                }
            } else if row.joined {
                MenuRow(Icons.message, "Mark as unread") {
                    sheet.close { client.room(command: .setMarkedUnread(roomId: id, unread: true)) }
                }
            }
            MenuRow(Icons.link, "Copy link") {
                sheet.close { client.room(command: .makeLink(roomId: id, eventId: nil)) }
            }
            if row.joined {
                let place = summary?.place ?? .normal
                let setPlace = { (next: RoomPlace) in client.room(command: .setPlace(roomId: id, place: next)) }
                PlaceRow(sheet: sheet, icon: Icons.starOutline, name: "Favorite", place: .favourite, current: place, onPlace: setPlace)
                PlaceRow(sheet: sheet, icon: Icons.arrowDown, name: "Low priority", place: .lowPriority, current: place, onPlace: setPlace)
                MenuRow(modeIcon(state.rules?.rooms[id]), "Notifications", opens: true) { step = .notify }
                MenuRow(Icons.image, picturesAndVideos, opens: true) { step = .previews }
                JumpToDateRow(state: state, roomId: id, sheet: sheet)
            }
            if state.call.state?.roomId == id {
                MenuRow(Icons.hangUp, "Disconnect", danger: true) { sheet.close { client.leaveCall() } }
            } else if row.joined, !row.direct, state.may(\.call, in: id) {
                MenuRow(Icons.phone, "Join voice") {
                    sheet.close { state.joinCall(id) }
                }
            }
            if row.joined, space != nil || !row.direct {
                MenuDivider()
                if state.may(\.invite, in: id) {
                    MenuRow(Icons.accountPlus, "Invite people") {
                        sheet.close { state.page = .invite(id: id) }
                    }
                }
                MenuRow(Icons.settings, "Room settings") {
                    sheet.close { state.page = .roomSettings(id: id) }
                }
            }
            if let space, state.mayMove(id, in: space) {
                MoveRows(state: state, sheet: sheet, space: space, id: id) { step = .move }
            }
            if row.joined {
                MenuDivider()
                MenuRow(Icons.flag, "Report room", danger: true) {
                    sheet.close { state.show(.reason(.report(.room(value: id), name: row.name))) }
                }
                if summary?.serverNotices != true {
                    MenuRow(Icons.doorOpen, row.direct ? "Close conversation" : "Leave room", danger: true) {
                        sheet.close { state.show(.leave(id: id, name: row.name, direct: row.direct)) }
                    }
                }
            }
        }
    }
}

private struct MoveRows: View {
    let state: AppState
    let sheet: SheetScope
    let space: String
    let id: String
    let onCategory: () -> Void

    var body: some View {
        MenuRow(Icons.chevronUp, "Move up") { move(.up) }
        MenuRow(Icons.chevronDown, "Move down") { move(.down) }
        MenuRow(Icons.folderMove, "Move to category", opens: true, onClick: onCategory)
    }

    private func move(_ place: Place) {
        sheet.close { state.client.server(command: .moveChannel(spaceId: space, roomId: id, place: place)) }
    }
}

private struct PlaceRow: View {
    let sheet: SheetScope
    let icon: Icon
    let name: String
    let place: RoomPlace
    let current: RoomPlace
    let onPlace: (RoomPlace) -> Void

    var body: some View {
        let there = current == place
        MenuRow(icon, name, checked: there) {
            sheet.close { onPlace(there ? .normal : place) }
        }
    }
}

struct SpaceMenu: View {
    private enum Step { case notify, profile, create(CreateTarget) }

    let state: AppState
    let id: String
    let onClosed: () -> Void
    @State private var step: Step?

    var body: some View {
        Sheet(title: title, onBack: step == nil ? nil : { step = nil }, onClosed: onClosed) { sheet in
            switch step {
            case .notify: NotifyRows(state: state, id: id, space: true, sheet: sheet)
            case .profile: SpaceProfileForm(state: state, id: id) { sheet.close() }
            case .create(let target): CreateForm(state: state, target: target) { sheet.close() }
            case nil: choices(sheet)
            }
        }
    }

    private var name: String { state.rooms.spaces.first { $0.id == id }?.name ?? "" }

    private var title: String {
        switch step {
        case .notify: "Notifications"
        case .profile: "Your profile in \(name)"
        case .create(let target): CreateTarget?(target).title
        case nil: name
        }
    }

    @ViewBuilder private func choices(_ sheet: SheetScope) -> some View {
        let hidden = state.preferences.now.hideMutedRooms
        Group {
            MenuRow(Icons.checkAll, "Mark all as read") {
                sheet.close { state.client.changeMembership(change: .markSpaceRead(value: id)) }
            }
            MenuRow(Icons.link, "Copy link") {
                sheet.close { state.client.room(command: .makeLink(roomId: id, eventId: nil)) }
            }
            MenuRow(modeIcon(state.rules?.spaces[id]), "Notifications", opens: true) { step = .notify }
            MenuDivider()
            if state.may(\.invite, in: id) {
                MenuRow(Icons.accountPlus, "Invite people") {
                    sheet.close { state.page = .invite(id: id) }
                }
            }
            MenuRow(Icons.settings, "Space settings") {
                sheet.close { state.page = .roomSettings(id: id) }
            }
            MenuRow(Icons.accountEdit, "Space profile", opens: true) { step = .profile }
            if state.may(\.manageRooms, in: id) {
                MenuRow(Icons.channel, "Create room", opens: true) {
                    step = .create(CreateTarget(spaceId: id, parent: nil, kind: .room))
                }
                MenuRow(Icons.folderPlus, "Create category", opens: true) {
                    step = .create(CreateTarget(spaceId: id, parent: nil, kind: .category))
                }
            }
            MenuRow(hidden ? Icons.eye : Icons.eyeOff, hidden ? "Show muted rooms" : "Hide muted rooms") {
                sheet.close {
                    state.preferences.change { $0.hideMutedRooms = !hidden }
                    state.rooms.refresh()
                }
            }
            MenuDivider()
            MenuRow(Icons.doorOpen, "Leave space", danger: true) {
                sheet.close { state.show(.leaveSpace(id: id, name: name)) }
            }
        }
    }
}

struct CategoryMenu: View {
    private enum Step { case move, create(CreateTarget) }

    let state: AppState
    let id: String
    let name: String
    let onClosed: () -> Void
    @State private var step: Step?

    var body: some View {
        if let space = state.rooms.view.space {
            Sheet(title: title, onBack: step == nil ? nil : { step = nil }, onClosed: onClosed) { sheet in
                switch step {
                case .move: CategoryRows(state: state, spaceId: space, id: id, sheet: sheet)
                case .create(let target): CreateForm(state: state, target: target) { sheet.close() }
                case nil: choices(sheet, space)
                }
            }
        }
    }

    private var title: String {
        switch step {
        case .move: "Move to category"
        case .create(let target): CreateTarget?(target).title
        case nil: name
        }
    }

    @ViewBuilder private func choices(_ sheet: SheetScope, _ space: String) -> some View {
        if state.may(\.manageRooms, in: id) {
            MenuRow(Icons.channel, "Create room", opens: true) {
                step = .create(CreateTarget(spaceId: space, parent: id, kind: .room))
            }
            MenuRow(Icons.folderPlus, "Create category inside", opens: true) {
                step = .create(CreateTarget(spaceId: space, parent: id, kind: .category))
            }
            MenuDivider()
        }
        MenuRow(Icons.settings, "Category settings") {
            sheet.close { state.page = .roomSettings(id: id) }
        }
        if state.mayMove(id, in: space) {
            MoveRows(state: state, sheet: sheet, space: space, id: id) { step = .move }
        }
    }
}

private struct CategoryRows: View {
    let state: AppState
    let spaceId: String
    let id: String
    let sheet: SheetScope

    var body: some View {
        let categories = state.rooms.channelsOf(spaceId).filter { $0.kind == .category && $0.id != id }
        let targets = ([(spaceId, "No category")] + categories.map { ($0.id, $0.name) })
            .filter { state.may(\.manageRooms, in: $0.0) }
        ForEach(targets, id: \.0) { target, name in
            MenuRow(Icons.folderMove, name) {
                sheet.close {
                    state.client.server(
                        command: .moveChannel(spaceId: spaceId, roomId: id, place: .into(value: target))
                    )
                }
            }
        }
    }
}
