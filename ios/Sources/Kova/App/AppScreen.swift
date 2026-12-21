import KovaCore
import SwiftUI

struct AppScreen: View {
    let launch: Launch
    @State private var choosingLook = false

    var body: some View {
        ZStack {
            Palette.background.ignoresSafeArea()
            if let state = launch.state {
                VStack(spacing: 0) {
                    IncomingBar(state: state)
                    Shown(state: state).portalHost()
                }
                .kovaEnvironment(state)
                VStack {
                    WorkingLine(toasts: state.toasts) { state.client.cancelWork() }
                    Spacer()
                    ToastHost(toasts: state.toasts)
                }
                if state.preferences.now.sharesReports == nil {
                    ReportQuestion {
                        state.answerReports($0)
                        choosingLook = true
                    }
                } else if choosingLook {
                    LookQuestion(state: state) { choosingLook = false }
                }
            } else if let problem = launch.problem {
                PageIntro(title: "Kova couldn't start", hint: problem).padding(Sizes.padding)
            }
        }
        .type(.body)
    }
}

private struct Shown: View {
    let state: AppState

    var body: some View {
        ZStack {
            screen
            prompts
        }
    }

    @ViewBuilder private var screen: some View {
        switch state.screen {
        case .starting: Color.clear
        case .login(let login):
            LoginScreen(
                state: login,
                onScan: { state.show(.scanToLogIn) },
                onBack: state.canGoBack ? { state.goBack() } : nil
            )
            Overlays(state: state)
        case .unlock(let refusals): UnlockScreen(client: state.client, refusals: refusals)
        case .chats:
            if state.locked {
                LockedAccountScreen(
                    contacts: contactLines(state.support),
                    onLogOut: { state.client.logout() }
                )
            } else {
                chats
            }
        }
    }

    @ViewBuilder private var chats: some View {
        VStack(spacing: 0) {
            CallBar(state: state)
            EncryptionBanner(state: state)
            ChatsScreen(state: state)
        }
        Overlays(state: state)
        if state.call.state != nil, state.call.open { CallScreen(state: state) }
    }

    @ViewBuilder private var prompts: some View {
        let settings = state.settings
        if let key = settings.recoveryKey, !settings.keyInPage { RecoveryKeyPrompt(state: state, key: key) }
        if let verification = settings.verification {
            VerificationPrompt(state: state, verification: verification)
        }
        if let qr = settings.qr {
            QrLoginPrompt(state: state, event: qr, loggingIn: state.screen.login != nil)
        }
        if let open = settings.bridges.opened { BridgePrompt(model: settings.bridges, open: open) }
        if let auth = state.auth { AuthDialog(prompt: auth) { state.answerAuth($0) } }
    }
}

func contactLines(_ support: ServerSupport?) -> [String] {
    let people = (support?.contacts ?? []).compactMap { contact -> String? in
        guard let address = contact.matrixId ?? contact.email else { return nil }
        let role = switch contact.role.split(separator: ".").last {
        case "admin": "Admin"
        case "security": "Security"
        default: "Contact"
        }
        return "\(role): \(address)"
    }
    return people + [support?.page].compactMap(\.self)
}
