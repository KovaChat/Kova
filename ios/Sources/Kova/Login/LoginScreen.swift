import KovaCore
import SwiftUI

private let formWidth: CGFloat = 420
private let wordmarkInset: CGFloat = 10
private let pagePadding = Sizes.padding * 1.5

struct LoginScreen: View {
    let state: LoginState
    let onScan: () -> Void
    let onBack: (() -> Void)?

    var body: some View {
        AuthPage {
            Intro(state: state)
            if let notice = state.notice { LoginNotice(message: notice) }
            LoginForm(state: state, onScan: onScan)
            if let error = state.error { ProblemLine(message: error) }
            LoginLinks(state: state)
            if let onBack { TextLink("Back to your account", onClick: onBack) }
        }
    }
}

struct AuthPage<Content: View>: View {
    @ViewBuilder let content: () -> Content
    @State private var viewport: CGFloat = 0

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Sizes.padding) {
                Wordmark()
                    .offset(x: -wordmarkInset)
                    .padding(.bottom, Sizes.padding)
                content()
            }
            .frame(maxWidth: formWidth, alignment: .leading)
            .padding(pagePadding)
            .frame(maxWidth: .infinity, minHeight: viewport)
        }
        .scrollDismissesKeyboard(.interactively)
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { viewport = $0 }
        .background(Palette.background.ignoresSafeArea())
    }
}

struct PageIntro: View {
    let title: String
    let hint: String

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.gap / 2) {
            KovaText(title, style: .page).accessibilityAddTraits(.isHeader)
            KovaText(hint, color: Palette.muted)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct ProblemLine: View {
    let message: String

    var body: some View {
        HStack(alignment: .top, spacing: Sizes.gap) {
            Glyph(Icons.alertCircle, color: Palette.error)
            KovaText(message, color: Palette.error)
        }
        .accessibilityElement(children: .combine)
        .onChange(of: message, initial: true) { _, now in
            UIAccessibility.post(notification: .announcement, argument: now)
        }
    }
}

private struct Intro: View {
    let state: LoginState

    var body: some View {
        if let ended = state.ended, ended.again {
            PageIntro(
                title: "Log in again",
                hint: "Your session as \(ended.userId) has ended. Your messages and encryption keys are still on this device."
            )
        } else if state.code != nil {
            PageIntro(
                title: "Log in with a code",
                hint: "Enter this code on a phone or computer where you are logged in to your account."
            )
        } else if state.page == .welcome {
            PageIntro(
                title: "Welcome to Kova",
                hint: "Kova is a chat app for Matrix, an open network that no single company owns."
            )
        } else if state.page == .register && state.onSuggested {
            PageIntro(
                title: "Create an account",
                hint: "Your account lives on \(suggestedHomeserver), a free homeserver. You can talk to everyone on Matrix with it."
            )
        } else if let methods = state.methods {
            switch state.page {
            case .welcome: EmptyView()
            case .logIn: PageIntro(title: "Log in", hint: "On \(methods.homeserver)")
            case .register: PageIntro(title: "Create an account", hint: "On \(methods.homeserver)")
            case .reset:
                PageIntro(
                    title: "Set a new password",
                    hint: "Your homeserver sends a link to the email address of your account. Open it, then come back here."
                )
            }
        } else {
            PageIntro(
                title: "Log in to Matrix",
                hint: "Your homeserver is where your account lives, like matrix.org. Kova asks it how you can log in."
            )
        }
    }
}

private struct LoginNotice: View {
    let message: String

    var body: some View {
        KovaText(message)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Sizes.fieldPadding)
            .background(Palette.field, in: Shapes.small)
    }
}

private struct LoginLinks: View {
    let state: LoginState

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Sizes.padding) { links }
            VStack(alignment: .leading, spacing: 0) { links }
        }
    }

    @ViewBuilder private var links: some View {
        if state.busy == .browser || state.code != nil {
            TextLink("Cancel") { state.cancel() }
        } else if let methods = state.methods {
            if state.page != .logIn {
                TextLink("Back to log in") { state.show(.logIn) }
            } else {
                if !state.again && methods.takesNewAccounts {
                    TextLink("Create an account") { state.show(.register) }
                }
                if methods.password && !state.withPassword {
                    TextLink("Log in with a password") { state.withPassword = true }
                } else if methods.password && !methods.oauth && !state.again {
                    TextLink("Forgot password?") { state.show(.reset) }
                }
            }
            TextLink(state.again ? "Use another account" : "Change homeserver") { state.changeHomeserver() }
        } else if state.again {
            TextLink("Use another account") { state.changeHomeserver() }
        } else if state.page != .welcome {
            TextLink("Back") { state.welcome() }
        }
    }
}
