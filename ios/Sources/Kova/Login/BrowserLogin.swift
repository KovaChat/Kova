import AuthenticationServices
import KovaCore
import UIKit

private let loginScheme = "com.github.alessiodam.kova"
private let webSchemes = ["https", "http"]

@MainActor
final class BrowserLogin: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let shared = BrowserLogin()
    private var session: ASWebAuthenticationSession?

    func open(_ url: URL, onReturn: @escaping (URL) -> Void, onCancel: @escaping () -> Void) {
        session?.cancel()
        let started = ASWebAuthenticationSession(url: url, callback: .customScheme(loginScheme)) { returned, error in
            Task { @MainActor in
                self.session = nil
                if let returned {
                    onReturn(returned)
                } else if (error as? ASWebAuthenticationSessionError)?.code == .canceledLogin {
                    onCancel()
                }
            }
        }
        started.presentationContextProvider = self
        session = started
        if !started.start() {
            session = nil
            onCancel()
        }
    }

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        MainActor.assumeIsolated {
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            if let window = scenes.flatMap(\.windows).first(where: \.isKeyWindow) { return window }
            if let scene = scenes.first { return UIWindow(windowScene: scene) }
            return ASPresentationAnchor()
        }
    }
}

extension AppState {
    func openLogin(_ url: String) {
        guard let address = URL(string: url), webSchemes.contains(address.scheme?.lowercased() ?? "") else {
            openBrowser(url)
            return
        }
        BrowserLogin.shared.open(address) { [weak self] returned in
            guard let self else { return }
            if !client.browserReturned(url: returned.absoluteString) {
                toasts.error("That login is not waiting any more. Start it again.")
            }
        } onCancel: { [weak self] in
            self?.screen.login?.cancel()
        }
    }
}
