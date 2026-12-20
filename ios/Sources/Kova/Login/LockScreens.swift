import KovaCore
import SwiftUI

private let webPrefix = "https://"

struct UnlockScreen: View {
    let client: Client
    let refusals: Int
    @State private var password = ""
    @State private var opening = false
    @State private var forgetting = false

    var body: some View {
        AuthPage {
            if forgetting { forget } else { unlockForm }
        }
        .onChange(of: refusals) {
            opening = false
            password = ""
        }
    }

    @ViewBuilder private var forget: some View {
        PageIntro(
            title: "Forgot your app password?",
            hint: "Nobody can recover this password. You can remove the saved logins from this phone and log in again. Your account and its messages stay on your homeserver. You need your recovery key or another device to read encrypted ones."
        )
        HStack(spacing: Sizes.gap) {
            KovaButton("Remove the logins", kind: .danger) {
                client.forgetLockedStorage()
                forgetting = false
                opening = true
            }
            KovaButton("Go back", kind: .quiet) { forgetting = false }
        }
    }

    @ViewBuilder private var unlockForm: some View {
        PageIntro(title: "Kova is locked", hint: "Enter your app password to open your account.")
        SecretField(text: $password, "App password", onDone: unlock).textContentType(.password)
        if refusals > 0 && !opening {
            ProblemLine(message: "That is not the right password. Try again.")
        }
        HStack(spacing: Sizes.gap) {
            KovaButton(opening ? "Opening" : "Unlock", kind: .primary, enabled: !opening, onClick: unlock)
            if !opening {
                KovaButton("Forgot it", kind: .quiet) { forgetting = true }
            }
        }
    }

    private func unlock() {
        guard !opening, !password.isEmpty else { return }
        opening = true
        client.unlockStorage(password: password)
    }
}

struct LockedAccountScreen: View {
    let contacts: [String]
    let onLogOut: () -> Void

    var body: some View {
        AuthPage {
            PageIntro(
                title: "This account is locked",
                hint: "The admin of your homeserver locked it. Ask them why, and how to get it back. Kova checks again by itself."
            )
            if !contacts.isEmpty {
                Labeled("Homeserver contacts") {
                    ForEach(contacts, id: \.self) { line in
                        if line.hasPrefix(webPrefix) {
                            PageLink(name: line, url: line)
                        } else {
                            KovaText(line)
                        }
                    }
                }
            }
            KovaButton("Log out", kind: .danger, onClick: onLogOut)
        }
    }
}
