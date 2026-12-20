import KovaCore
import SwiftUI

private let topicLines = 8

enum Step {
    case open, join, ask, withdraw, banned, closed

    var accept: String? {
        switch self {
        case .open: "Open"
        case .join: "Join"
        case .ask: "Ask to join"
        case .withdraw: "Withdraw request"
        case .banned, .closed: nil
        }
    }

    var note: String? {
        switch self {
        case .open, .join: nil
        case .ask: "An admin or moderator has to let you in."
        case .withdraw: "You asked to join. An admin or moderator answers it."
        case .banned: "You are banned from here."
        case .closed: "You need an invite to join."
        }
    }
}

func stepFor(_ preview: RoomPreview) -> Step {
    switch preview.relation {
    case .joined: return .open
    case .knocked: return .withdraw
    case .banned: return .banned
    case .invited: return .join
    case .unknown, .left:
        switch preview.join {
        case .open, .spaceMembers, .unknown: return .join
        case .knock, .spaceMembersOrKnock: return .ask
        case .invite: return .closed
        }
    }
}

struct RoomCard: View {
    let state: AppState
    let address: String
    let onClosed: () -> Void
    @State private var reason = ""

    var body: some View {
        let answer = state.card
        let preview: RoomPreview? = if case .loaded(let value) = answer { value } else { nil }
        let step = preview.map(stepFor)
        Sheet(title: title(answer), onClosed: onClosed) { sheet in
            VStack(alignment: .leading, spacing: Sizes.fieldPadding) {
                if answer == nil { Spinner() }
                if let problem = problem(answer) { KovaText(problem, style: .label) }
                if let preview { PreviewCard(preview: preview) }
                if let note = step?.note { KovaText(note, style: .label) }
                if let preview, preview.canPeek, step != .open {
                    KovaButton("Look inside") {
                        sheet.close {
                            state.show(.peek(name: preview.name, PeekModel(state.client, roomId: preview.id, failed: { state.failed($0) })))
                        }
                    }
                }
                if step == .ask { Field(text: $reason, "Say who you are, if you want to") }
                if let preview, let step, let accept = step.accept {
                    KovaButton(accept, kind: step == .withdraw ? .danger : .primary, wide: true) {
                        let typed = reason.trimmed
                        sheet.close { take(preview, step, typed.isEmpty ? nil : typed) }
                    }
                }
            }
            .padding(.horizontal, Sizes.gap)
            .padding(.vertical, Sizes.fieldPadding)
        }
    }

    private func title(_ answer: PreviewAnswer?) -> String {
        switch answer {
        case nil: "Looking for the room"
        case .failed: "Couldn't find this room"
        case .loaded(let value): value.isSpace ? "Space" : "Room"
        }
    }

    private func problem(_ answer: PreviewAnswer?) -> String? {
        if case .failed(let problem) = answer { problem.message } else { nil }
    }

    private func take(_ preview: RoomPreview, _ step: Step, _ reason: String?) {
        switch step {
        case .open: state.openWhenJoined(preview.id)
        case .join:
            if preview.relation == .invited {
                state.openRoom(preview.id)
            } else {
                state.rooms.joinAddress(address)
            }
        case .ask: state.client.changeMembership(change: .knock(address: address, reason: reason))
        case .withdraw: state.client.changeMembership(change: .leave(value: preview.id))
        case .banned, .closed: break
        }
    }
}

private struct PreviewCard: View {
    let preview: RoomPreview

    var body: some View {
        let members = preview.members == 1 ? "1 member" : "\(preview.members) members"
        HStack(spacing: Sizes.fieldPadding) {
            if preview.isSpace {
                SpaceTile(name: preview.name, media: preview.avatar, open: true)
            } else {
                Avatar(preview.id, preview.avatar, size: Sizes.avatarRail)
            }
            VStack(alignment: .leading, spacing: 0) {
                KovaText(preview.name, style: .strong, lines: 2)
                KovaText(
                    [preview.address, members].compactMap(\.self).joined(separator: ", "),
                    style: .label,
                    color: Palette.muted
                )
            }
        }
        if !preview.topic.isEmpty { KovaText(preview.topic, lines: topicLines) }
    }
}

struct LeavePrompt: View {
    let state: AppState
    let id: String
    let name: String
    let direct: Bool
    let onClosed: () -> Void

    var body: some View {
        Prompt(
            direct ? "Close the conversation with \(name)?" : "Leave \(name)?",
            accept: direct ? "Close" : "Leave",
            hint: "You can join again later if the room is open to you.",
            danger: true,
            onAccept: {
                state.client.changeMembership(change: .leave(value: id))
                if state.chat?.room.id == id { state.closeRoom() }
                onClosed()
            },
            onClose: onClosed
        )
    }
}
