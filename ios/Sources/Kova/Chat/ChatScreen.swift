import AVFoundation
import KovaCore
import SwiftUI

struct ChatScreen: View {
    let state: AppState
    let chat: ChatModel
    @State private var lastSide: Side?
    @Environment(\.people) private var people

    var body: some View {
        SidePane(open: chat.side != nil, onClose: { chat.closeSide() }) {
            pane
        } side: {
            side(chat.side ?? lastSide)
        }
        .onChange(of: chat.side.map(sideKey)) { _, _ in if let side = chat.side { lastSide = side } }
    }

    private var title: String {
        chat.room.directUser.map { people?.name($0, chat.room.name) ?? chat.room.name } ?? chat.room.name
    }

    private var picture: Avatar? {
        let room = chat.room
        guard room.isDirect || room.avatar != nil else { return nil }
        return Avatar(
            room.directUser ?? room.id,
            room.avatar,
            size: Sizes.avatarList,
            presence: room.directUser.flatMap { presenceColor(people?.presence[$0]?.presence) }
        )
    }

    private var pane: some View {
        VStack(spacing: 0) {
            Header(title, detail: chat.room.topic, back: { state.closeRoom() }, picture: picture, actions: {
                VoiceButton(state: state, chat: chat)
                IconButton(Icons.members, "Members") { chat.show(.members) }
                IconButton(Icons.more, "Room menu") { state.show(.chatMenu(chat)) }
            })
            ConversationView(state: state, chat: chat, conversation: chat.main, placeholder: "Message \(title)")
                .id(ObjectIdentifier(chat.main))
        }
        .background(Palette.background.ignoresSafeArea())
    }

    @ViewBuilder private func side(_ side: Side?) -> some View {
        switch side {
        case .members: MembersPane(state: state, chat: chat)
        case .pins: PinsPane(state: state, chat: chat)
        case .search(let model): SearchPane(state: state, chat: chat, model: model)
        case .threads: ThreadsPane(state: state, chat: chat)
        case .thread(let conversation, _):
            VStack(spacing: 0) {
                Header("Thread", detail: title, back: { chat.closeSide() })
                ConversationView(state: state, chat: chat, conversation: conversation, placeholder: "Reply in thread")
                    .id(ObjectIdentifier(conversation))
            }
            .background(Palette.background.ignoresSafeArea())
        case nil: EmptyView()
        }
    }

    private func sideKey(_ side: Side) -> String {
        switch side {
        case .members: "members"
        case .threads: "threads"
        case .pins: "pins"
        case .search(let model): "search \(ObjectIdentifier(model).hashValue)"
        case .thread(let conversation, _): "thread \(conversation.rootId ?? "")"
        }
    }
}

private struct VoiceButton: View {
    let state: AppState
    let chat: ChatModel

    var body: some View {
        let id = chat.room.id
        let count = (state.rooms.room(id) ?? chat.room).callMembers.count
        let here = state.call.state?.roomId == id
        if count > 0 { Line("\(count)", style: .small, color: Palette.live) }
        if here || chat.room.may(\.call) {
            IconButton(
                Icons.phone,
                here ? "Call view"
                    : count == 0 ? "Join voice"
                    : count == 1 ? "Join voice, 1 person is in the call"
                    : "Join voice, \(count) people are in the call",
                color: count > 0 || here ? Palette.live : Palette.textSecondary
            ) {
                state.joinCall(id)
            }
        }
    }
}

@MainActor
func withMicrophone(_ state: AppState, _ act: @escaping () -> Void) {
    switch AVAudioApplication.shared.recordPermission {
    case .granted: act()
    case .undetermined:
        AVAudioApplication.requestRecordPermission { allowed in
            Task { @MainActor in
                if allowed { act() } else { state.toasts.error("Kova is not allowed to use the microphone.") }
            }
        }
    default: state.toasts.error("Kova is not allowed to use the microphone.")
    }
}

extension AppState {
    func withMicrophone(_ act: @escaping () -> Void) { Kova.withMicrophone(self, act) }

    func joinCall(_ roomId: String) {
        if call.state?.roomId == roomId {
            call.show(true)
        } else if call.elsewhere?.roomId == roomId
            || rooms.room(roomId)?.callMembers.contains(where: { $0.userId == people.userId }) == true {
            show(.joinCall(roomId: roomId))
        } else {
            withMicrophone { self.client.joinCall(roomId: roomId) }
        }
    }
}
