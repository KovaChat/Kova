import KovaCore
import SwiftUI

private struct AuthText {
    let title: String
    let hint: String
    let accept: String
}

struct AuthDialog: View {
    let prompt: AuthPrompt
    let onAnswer: (AuthAnswer) -> Void
    @State private var input = ""

    var body: some View {
        let text = authText(prompt.stage, prompt.action)
        Prompt(
            text.title,
            accept: text.accept,
            hint: text.hint,
            error: prompt.problem,
            onAccept: accept,
            onClose: { onAnswer(.cancel) }
        ) {
            switch prompt.stage {
            case .password:
                SecretField(text: $input, "Account password", onDone: accept).textContentType(.password)
            case .registrationToken:
                Field(text: $input, "Registration token", keyboard: .name, onDone: accept)
            case .email:
                Field(text: $input, "Email address", keyboard: .email, onDone: accept)
                    .textContentType(.emailAddress)
            case .phoneCode:
                Field(text: $input, "Code", keyboard: .number, onDone: accept).textContentType(.oneTimeCode)
            case .terms(let policies):
                ForEach(policies, id: \.url) { PageLink(name: $0.name, url: $0.url) }
            case .browser(let url):
                PageLink(name: "Open the page", url: url)
            case .emailSent:
                EmptyView()
            }
        }
    }

    private func accept() {
        let typed = input.trimmingCharacters(in: .whitespacesAndNewlines)
        if !asksForText(prompt.stage) {
            onAnswer(.continue)
        } else if !typed.isEmpty {
            onAnswer(.text(value: typed))
        }
    }
}

struct PageLink: View {
    let name: String
    let url: String
    @Environment(\.openURL) private var openURL

    var body: some View {
        TextLink(name) {
            if let address = URL(string: url) { openURL(address) }
        }
    }
}

private func asksForText(_ stage: AuthStage) -> Bool {
    switch stage {
    case .password, .registrationToken, .email, .phoneCode: true
    case .terms, .emailSent, .browser: false
    }
}

private func authText(_ stage: AuthStage, _ action: String) -> AuthText {
    switch stage {
    case .password:
        AuthText(
            title: "Enter your password",
            hint: "Your homeserver asks for it to \(action). It is only sent there and never stored.",
            accept: "Confirm"
        )
    case .registrationToken:
        AuthText(
            title: "Enter your token",
            hint: "This homeserver only lets people join with a registration token from its admin.",
            accept: "Continue"
        )
    case .terms:
        AuthText(
            title: "Read the terms",
            hint: "The homeserver asks you to accept these before you can \(action).",
            accept: "I agree"
        )
    case .email:
        AuthText(
            title: "Enter your email address",
            hint: "The homeserver sends a link there to check that it is yours.",
            accept: "Send the link"
        )
    case .emailSent(let address):
        AuthText(
            title: "Check your email",
            hint: "Open the link we sent to \(address), then continue here.",
            accept: "Continue"
        )
    case .phoneCode(let number):
        AuthText(title: "Check your phone", hint: "Enter the code we sent to \(number).", accept: "Continue")
    case .browser:
        AuthText(
            title: "Finish in your browser",
            hint: "Your homeserver wants to confirm on its own page that you can \(action).",
            accept: "I'm done"
        )
    }
}
