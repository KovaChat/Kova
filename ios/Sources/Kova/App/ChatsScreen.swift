import KovaCore
import SwiftUI

struct ChatsScreen: View {
    let state: AppState
    @State private var lastPage: Page?
    @State private var lastChat: ChatModel?

    var body: some View {
        SlidingPane(open: state.page != nil, onClose: close) {
            Panes(open: state.chat != nil, onClose: { state.closeRoom() }) {
                RoomsScreen(state: state)
            } empty: {
                PageIntro(title: "Welcome to Kova", hint: emptyHint)
            } above: {
                if let chat = state.chat ?? lastChat {
                    ChatScreen(state: state, chat: chat).id(ObjectIdentifier(chat))
                }
            }
        } above: {
            if let page = state.page ?? lastPage { shown(page) }
        }
        .onChange(of: state.page) { _, page in if let page { lastPage = page } }
        .onChange(of: state.chat.map(ObjectIdentifier.init)) { _, _ in
            if let chat = state.chat { lastChat = chat }
        }
    }

    private var emptyHint: String {
        let view = state.rooms.view
        guard view.navigation.sidebar.isEmpty else { return "Pick a room on the left, or start something new." }
        guard let space = view.space else {
            return "You are not in any rooms yet. Join one, message someone, or create a room or space."
        }
        return state.may(\.manageRooms, in: space)
            ? "This space has no rooms yet. Create one to get started." : "This space has no rooms yet."
    }

    @ViewBuilder private func shown(_ page: Page) -> some View {
        switch page {
        case .find: FindPage(state: state, onBack: close)
        case .explore: ExplorePage(state: state, onBack: close)
        case .inbox: InboxScreen(state: state, onBack: close)
        case .myDevices: MyDevicesPage(state: state, onBack: close)
        case .invites: InvitesPage(state: state, onBack: close)
        case .settings: SettingsScreen(state: state, onBack: close)
        case .roomSettings(let id, let back):
            ManageScreen(state: state, model: state.manage(id)) { state.page = back }
        case .invite(let id, let back):
            InvitePage(state: state, model: state.manage(id)) { state.page = back }
        }
    }

    private func close() {
        switch state.page {
        case .roomSettings(_, let back), .invite(_, let back): state.page = back
        default: state.page = nil
        }
    }
}
