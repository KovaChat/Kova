import SwiftUI
import UserNotifications

struct NotifyLine: View {
    let preferences: Preferences
    @State private var undecided = false

    var body: some View {
        VStack(spacing: 0) {
            if undecided, !preferences.askedToNotify {
                Separator()
                HStack(spacing: 0) {
                    MenuRow(Icons.bellOutline, "Turn on notifications", onClick: ask)
                    IconButton(Icons.close, "Not now") { preferences.notifyAsked() }
                }
            }
        }
        .task {
            let settings = await UNUserNotificationCenter.current().notificationSettings()
            undecided = settings.authorizationStatus == .notDetermined
        }
    }

    private func ask() {
        preferences.notifyAsked()
        Task {
            _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge])
        }
    }
}
