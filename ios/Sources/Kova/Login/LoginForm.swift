import KovaCore
import SwiftUI

private let codeSize: CGFloat = 32

struct LoginForm: View {
    @Bindable var state: LoginState
    let onScan: () -> Void

    var body: some View {
        if let code = state.code {
            CodeCard(code: code)
        } else if state.page == .welcome {
            Welcome(state: state)
        } else if let methods = state.methods {
            switch state.page {
            case .welcome: EmptyView()
            case .logIn: LogInForm(state: state, methods: methods)
            case .register: RegisterForm(state: state, methods: methods)
            case .reset: ResetForm(state: state)
            }
        } else if state.page == .register {
            Submit(state: state, label: "Try again")
        } else if state.again {
            Submit(state: state, label: "Asking your homeserver")
        } else {
            Labeled("Homeserver") {
                Field(
                    text: $state.homeserver,
                    "matrix.org",
                    keyboard: .url,
                    enabled: state.busy == .no,
                    onDone: state.submit
                )
                .textContentType(.URL)
            }
            Submit(state: state, label: "Continue")
            KovaButton("Scan a QR code", wide: true, onClick: onScan)
        }
    }
}

private struct Welcome: View {
    let state: LoginState

    var body: some View {
        WelcomeChoice(
            title: "I'm new to Matrix",
            hint: "Create a free account. It takes a minute.",
            onClick: state.registerAtSuggested
        )
        WelcomeChoice(
            title: "I already know Matrix",
            hint: "Log in, or pick a homeserver yourself.",
            onClick: state.knowMatrix
        )
    }
}

private struct WelcomeChoice: View {
    let title: String
    let hint: String
    let onClick: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.gap / 2) {
            KovaText(title, style: .title)
            KovaText(hint, color: Palette.muted)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(Sizes.padding)
        .background(Palette.field, in: Shapes.small)
        .pressable(action: onClick)
    }
}

private struct LogInForm: View {
    @Bindable var state: LoginState
    let methods: LoginMethods

    var body: some View {
        if methods.oauth {
            BrowserButton(state: state, label: "Continue in your browser", provider: nil)
        } else {
            ForEach(methods.providers, id: \.id) { provider in
                BrowserButton(state: state, label: "Continue with \(provider.name)", provider: provider)
            }
        }
        if methods.deviceCode && !state.again {
            KovaButton("Log in with a code", enabled: state.busy == .no, wide: true, onClick: state.submitCode)
        }
        if methods.qrCode && !state.again {
            KovaButton("Show a QR code", enabled: state.busy == .no, wide: true, onClick: state.submitQrCode)
        }
        if methods.password && state.withPassword {
            if !state.again { UserField(title: "Username or email address", user: $state.user, keyboard: .email) }
            PasswordField(title: "Password", password: $state.password, type: .password, onDone: state.submit)
            Submit(state: state, label: "Log in")
        }
        if !methods.password && !methods.oauth && methods.providers.isEmpty {
            ProblemLine(message: "This homeserver has no login method Kova can use.")
        }
    }
}

private struct RegisterForm: View {
    @Bindable var state: LoginState
    let methods: LoginMethods

    var body: some View {
        if methods.oauth {
            BrowserButton(state: state, label: "Create an account in your browser", provider: nil)
        } else {
            ForEach(methods.providers, id: \.id) { provider in
                BrowserButton(state: state, label: "Sign up with \(provider.name)", provider: provider)
            }
            UserField(title: "Username", user: $state.user, keyboard: .name)
            PasswordField(title: "Password", password: $state.password, type: .newPassword)
            PasswordField(title: "Password again", password: $state.repeated, type: .newPassword, onDone: state.submit)
            if methods.homeserver == suggestedHomeserver { HomeserverRules() }
            Submit(state: state, label: "Create account")
        }
    }
}

private struct HomeserverRules: View {
    var body: some View {
        KovaText(
            "\(suggestedHomeserver) has its own rules. Read them before you create an account.",
            color: Palette.muted
        )
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Sizes.padding) { links }
            VStack(alignment: .leading, spacing: 0) { links }
        }
    }

    private var links: some View {
        ForEach(suggestedHomeserverRules, id: \.label) { page in
            PageLink(name: page.label, url: page.url)
        }
    }
}

private struct ResetForm: View {
    @Bindable var state: LoginState

    var body: some View {
        Labeled("Email") {
            Field(text: $state.email, "The email address of your account", keyboard: .email)
                .textContentType(.emailAddress)
        }
        PasswordField(title: "New password", password: $state.password, type: .newPassword)
        PasswordField(title: "New password again", password: $state.repeated, type: .newPassword, onDone: state.submit)
        SwitchRow("Log out all other devices", on: state.logOutDevices) { state.logOutDevices = $0 }
        Submit(state: state, label: "Send the link")
    }
}

private struct UserField: View {
    let title: String
    @Binding var user: String
    let keyboard: Keyboards

    var body: some View {
        Labeled(title) {
            Field(text: $user, "Like alice", keyboard: keyboard).textContentType(.username)
        }
    }
}

private struct PasswordField: View {
    let title: String
    @Binding var password: String
    let type: UITextContentType
    var onDone: (() -> Void)?

    var body: some View {
        Labeled(title) {
            SecretField(text: $password, title, onDone: onDone).textContentType(type)
        }
    }
}

private struct Submit: View {
    let state: LoginState
    let label: String

    var body: some View {
        KovaButton(
            state.busy == .waiting ? "One moment" : label,
            kind: .primary,
            enabled: state.busy == .no,
            wide: true,
            onClick: state.submit
        )
    }
}

private struct BrowserButton: View {
    let state: LoginState
    let label: String
    let provider: LoginProvider?

    var body: some View {
        let waiting = state.busy == .browser
        let plain = state.methods?.password == true && state.withPassword
        let picture = provider?.icon.flatMap { state.icons[$0.key] }
        KovaButton(
            waiting ? "Finish in your browser" : label,
            kind: plain ? .plain : .primary,
            enabled: !waiting,
            wide: true,
            leading: {
                if let picture {
                    Image(uiImage: picture)
                        .resizable()
                        .scaledToFit()
                        .frame(width: Sizes.icon, height: Sizes.icon)
                        .accessibilityHidden(true)
                }
            },
            onClick: { state.submitBrowser(provider?.id) }
        )
    }
}

private struct CodeCard: View {
    let code: DeviceCode
    @Environment(\.openURL) private var openURL

    var body: some View {
        KovaText(code.code, style: .code.with(size: codeSize), color: Palette.textBright, align: .center)
            .textSelection(.enabled)
            .frame(maxWidth: .infinity)
            .padding(Sizes.padding)
            .background(Palette.field, in: Shapes.small)
        KovaText("Open \(code.url) on any device.")
        if let full = code.fullUrl, let url = URL(string: full) {
            KovaButton("Open it on this phone", wide: true) { openURL(url) }
        }
    }
}

struct Labeled<Content: View>: View {
    let title: String
    @ViewBuilder let content: () -> Content

    init(_ title: String, @ViewBuilder content: @escaping () -> Content) {
        self.title = title
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.gap) {
            KovaText(title, style: .label)
            content()
        }
    }
}
