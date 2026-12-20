import KovaCore
import SwiftUI

private let hourMs: UInt64 = 3_600_000
private let modes: [NotificationMode] = [.allMessages, .mentionsAndKeywords, .mute]

func modeLabel(_ mode: NotificationMode) -> String {
    switch mode {
    case .allMessages: "All messages"
    case .mentionsAndKeywords: "Mentions and keywords"
    case .mute: "Mute"
    }
}

func modeIcon(_ mode: NotificationMode?) -> Icon {
    switch mode {
    case nil: Icons.bellOutline
    case .allMessages: Icons.bellRing
    case .mentionsAndKeywords: Icons.bellBadge
    case .mute: Icons.bellOff
    }
}

struct NotifyRows: View {
    let state: AppState
    let id: String
    let space: Bool
    let sheet: SheetScope

    var body: some View {
        let rules = state.rules
        let client = state.client
        let mode = space ? rules?.spaces[id] : rules?.rooms[id]
        let set = { (choice: NotificationMode?) in
            client.notifications(
                command: space
                    ? .setSpace(spaceId: id, mode: choice)
                    : .setRooms(roomIds: [id], mode: choice)
            )
        }
        VStack(alignment: .leading, spacing: 0) {
            ForEach(modes, id: \.self) { choice in
                RadioRow(modeLabel(choice), selected: mode == choice) { set(choice) }
            }
            RadioRow("Use default", selected: mode == nil) { set(nil) }
            MenuDivider()
            if let muted = rules?.mutedUntil[id] {
                MenuRow(
                    Icons.bellRing,
                    "Turn back on",
                    detail: muted.map { "until \(state.clock.moment($0))" }
                ) {
                    sheet.close { client.notifications(command: .unmute(value: id)) }
                }
            } else {
                MenuRow(Icons.bellOff, "Mute for 1 hour") {
                    let until = UInt64(max(Date().timeIntervalSince1970, 0) * 1000) + hourMs
                    sheet.close { client.notifications(command: .mute(id: id, untilMs: until)) }
                }
                MenuRow(Icons.bellOff, "Mute until I turn it on") {
                    sheet.close { client.notifications(command: .mute(id: id, untilMs: nil)) }
                }
            }
        }
    }
}

struct AddMenu: View {
    private enum Step {
        case space, room

        var target: CreateTarget? {
            switch self {
            case .space: nil
            case .room: CreateTarget(spaceId: nil, parent: nil, kind: .room)
            }
        }
    }

    let state: AppState
    let onClosed: () -> Void
    @State private var step: Step?

    var body: some View {
        Sheet(
            title: step?.target.title,
            onBack: step == nil ? nil : { step = nil },
            onClosed: onClosed
        ) { sheet in
            if let step {
                CreateForm(state: state, target: step.target) { sheet.close() }
            } else {
                choices(sheet)
            }
        }
    }

    @ViewBuilder private func choices(_ sheet: SheetScope) -> some View {
        MenuRow(
            Icons.add,
            "Create a space",
            detail: "Your own group of rooms, with roles and invites.",
            opens: true
        ) { step = .space }
        MenuRow(
            Icons.channel,
            "Create a room",
            detail: "A private room for the people you invite, without a space.",
            opens: true
        ) { step = .room }
        MenuRow(
            Icons.compass,
            "Explore public spaces",
            detail: "Browse public rooms and spaces on your homeserver or another one."
        ) {
            sheet.close { state.page = .explore }
        }
        MenuRow(
            Icons.logIn,
            "Join with an address",
            detail: "Join a space or room, or message someone."
        ) {
            sheet.close { state.page = .find }
        }
    }
}
