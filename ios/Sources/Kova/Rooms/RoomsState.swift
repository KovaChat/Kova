import KovaCore
import SwiftUI

struct OwnPerson: Equatable {
    var userId: String
    var name: String
    var avatar: MediaRef?
    var presence: Presence
    var status: String?
}

struct Arriving: Equatable {
    let address: String
    let name: String
    let avatar: MediaRef?
}

struct RoomsView: Equatable {
    var navigation = Navigation()
    var place = RailPlace.direct
    var openRoom: String?
    var loading = false
    var joining: Set<String> = []
    var arriving: [Arriving] = []
    var own: OwnPerson?
    var connection = Connection.online

    var space: String? { place.space }
    var title: String { navigation.rail.first { $0.place == place }?.name ?? directMessages }
}

struct RoomsActions {
    let select: (RailPlace) -> Void
    let open: (SidebarRow) -> Void
    let roomMenu: (RoomRow) -> Void
    let callerMenu: (Caller) -> Void
    let spaceMenu: () -> Void
    let categoryMenu: (_ id: String, _ name: String) -> Void
    let addSpace: () -> Void
    let switcher: () -> Void
    let newMessage: () -> Void
    let profile: () -> Void
    let settings: () -> Void
}

func presenceColor(_ presence: Presence?) -> Color? {
    switch presence {
    case .online: Palette.live
    case .idle: Palette.idle
    case .doNotDisturb: Palette.error
    case .offline, nil: nil
    }
}

func ownStatus(_ own: OwnPerson) -> String {
    if let status = own.status { return status }
    return switch own.presence {
    case .online: "Online"
    case .idle: "Idle"
    case .doNotDisturb: "Do not disturb"
    case .offline: "Invisible"
    }
}
