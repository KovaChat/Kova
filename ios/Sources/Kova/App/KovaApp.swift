import SwiftUI
import UserNotifications

@main
struct KovaApp: App {
    @UIApplicationDelegateAdaptor(KovaDelegate.self) private var delegate
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            AppScreen(launch: delegate.launch)
                .preferredColorScheme(.dark)
                .statusBarHidden(false)
                .onOpenURL { delegate.launch.browserReturned($0.absoluteString) }
        }
        .onChange(of: phase, initial: true) { _, now in
            switch now {
            case .active: delegate.launch.shown()
            case .background: delegate.launch.hidden()
            default: break
            }
        }
    }
}

final class KovaDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    let launch = Launch()

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        launch.start()
        return true
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        MessageNotifications.presentation(notification)
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse
    ) async {
        await MainActor.run { launch.notificationOpened(response) }
    }
}
