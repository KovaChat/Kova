import KovaCore
import SwiftUI
import UserNotifications

private let modes: [NotificationMode] = [.allMessages, .mentionsAndKeywords]

func mayNotify() async -> Bool {
    let settings = await UNUserNotificationCenter.current().notificationSettings()
    return settings.authorizationStatus != .denied
}

struct NotificationsPage: View {
    let state: AppState
    let back: () -> Void
    @State private var keyword = ""
    @State private var allowed = true
    @Environment(\.scenePhase) private var phase

    var body: some View {
        let rules = state.rules
        let client = state.client
        SettingsPage("Notifications", hint: "What notifies you, synced with your other apps through your homeserver. Rooms and spaces can change this from their menu.", onBack: back) {
            SettingsGroup("This phone") {
                if !allowed {
                    ActionRow(
                        "Blocked by your phone",
                        detail: "Allow notifications for Kova, or messages and calls stay silent.",
                        action: "Allow",
                        primary: true
                    ) {
                        if let url = URL(string: UIApplication.openNotificationSettingsURLString) {
                            UIApplication.shared.open(url)
                        }
                    }
                }
                ChoiceToggle(
                    state,
                    "Show notifications",
                    "For new messages. Calls always ring. Only on this phone.",
                    \.notifications
                )
                Note("This build has no push service. Messages and calls only arrive while Kova is open.")
            }
            SettingsGroup("Notify me about") {
                ListRow("Direct messages", detail: "Every new message, or only mentions and keywords.")
                ModeRows(current: rules?.directDefault) {
                    client.notifications(command: .setDefault(direct: true, mode: $0))
                }
                ListRow("Rooms", detail: "Rooms with more than two people.")
                ModeRows(current: rules?.groupDefault) {
                    client.notifications(command: .setDefault(direct: false, mode: $0))
                }
                SwitchRow(
                    "@room",
                    on: rules?.roomMentions != false,
                    detail: "When someone mentions everyone in a room."
                ) { client.notifications(command: .setRoomMentions(value: $0)) }
            }
            SettingsGroup("Keywords") {
                ListRow("Add a keyword", detail: "Messages that contain it notify you like a mention.")
                Field(text: $keyword, "Keyword", onDone: add) { KovaButton("Add", onClick: add) }
                ForEach(rules?.keywords ?? [], id: \.self) { word in
                    ActionRow(word, detail: nil, action: "Remove") {
                        client.notifications(command: .removeKeyword(value: word))
                    }
                }
                if rules?.keywords.isEmpty != false { Note("No keywords yet.") }
            }
            EmailsGroup(state: state)
        }
        .task(id: phase) { if phase == .active { allowed = await mayNotify() } }
    }

    private func add() {
        guard !keyword.trimmed.isEmpty else { return }
        state.client.notifications(command: .addKeyword(value: keyword.trimmed))
        keyword = ""
    }
}

private struct ModeRows: View {
    let current: NotificationMode?
    let onChoose: (NotificationMode) -> Void

    var body: some View {
        ForEach(modes, id: \.self) { mode in
            RadioRow(modeLabel(mode), selected: current == mode) { onChoose(mode) }
        }
    }
}
