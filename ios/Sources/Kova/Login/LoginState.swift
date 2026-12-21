import KovaCore
import SwiftUI

private let passwordsDiffer = "The two passwords are not the same."
private let resetDone = "Your password is changed. Log in with the new one."

let suggestedHomeserver = "unredacted.org"
let suggestedHomeserverRules = [
    (label: "Rules", url: "https://unredacted.org/services/si/matrix/#:~:text=Chat%20service%20rules"),
    (label: "Terms of service", url: "https://unredacted.org/terms-of-service/"),
    (label: "Privacy policy", url: "https://unredacted.org/privacy-policy/"),
]

extension LoginMethods {
    var takesNewAccounts: Bool { registration || oauth }
}

enum LoginPage { case welcome, logIn, register, reset }

enum LoginBusy { case no, waiting, browser }

struct DeviceCode: Equatable {
    let code: String
    let url: String
    let fullUrl: String?
}

struct EndedSession: Equatable {
    let userId: String
    let again: Bool
}

@MainActor @Observable
final class LoginState {
    @ObservationIgnored private let client: Client
    var homeserver = "matrix.org"
    var user = ""
    var password = ""
    var repeated = ""
    var email = ""
    var icons: [String: UIImage] = [:]
    private(set) var page = LoginPage.welcome
    private(set) var busy = LoginBusy.no
    private(set) var methods: LoginMethods?
    private(set) var code: DeviceCode?
    private(set) var ended: EndedSession?
    private(set) var notice: String?
    private(set) var error: String?
    var withPassword = false
    var logOutDevices = true

    init(_ client: Client, ended: EndedSession? = nil, homeserver: String? = nil) {
        self.client = client
        self.ended = ended
        if ended != nil { page = .logIn }
        if let ended, !ended.again {
            notice = "You are logged out of \(ended.userId). The homeserver ended this session."
        } else if ended != nil, let homeserver {
            busy = .waiting
            client.discoverLogin(homeserver: homeserver)
        }
    }

    var again: Bool { ended?.again == true }

    var onSuggested: Bool { methods == nil || methods?.homeserver == suggestedHomeserver }

    func failed(_ message: String) {
        error = message
        busy = .no
        code = nil
    }

    func passwordReset() {
        show(.logIn)
        notice = resetDone
    }

    func discovered(_ found: LoginMethods) {
        guard page != .welcome else { return }
        for icon in found.providers.compactMap(\.icon) where icons[icon.key] == nil {
            client.loadLoginIcon(homeserver: found.homeserver, icon: icon)
        }
        withPassword = !found.ssoPreferred
        methods = found
        busy = .no
        if page == .register && !found.takesNewAccounts {
            page = .logIn
            error = "\(found.homeserver) takes no new accounts right now. Try another homeserver."
        }
    }

    func showCode(_ shown: DeviceCode) { code = shown }

    func show(_ next: LoginPage) {
        page = next
        notice = nil
        error = nil
        busy = .no
        password = ""
        repeated = ""
    }

    func back() {
        if code != nil || (busy != .no && methods != nil) {
            cancel()
        } else if methods == nil || (page == .register && onSuggested) {
            welcome()
        } else if page != .logIn {
            show(.logIn)
        } else {
            changeHomeserver()
        }
    }

    func changeHomeserver() {
        cancel()
        methods = nil
        ended = nil
        show(.logIn)
    }

    func welcome() {
        changeHomeserver()
        page = .welcome
    }

    func knowMatrix() {
        if busy == .no { show(.logIn) }
    }

    func cancel() {
        code = nil
        if busy != .no {
            client.cancelLogin()
            busy = .no
        }
    }

    func submitCode() {
        whenIdle { methods in
            client.loginWithCode(homeserver: methods.homeserver)
            busy = .waiting
        }
    }

    func submitQrCode() {
        whenIdle { client.loginWithQrCode(homeserver: $0.homeserver) }
    }

    func submitBrowser(_ provider: String?) {
        whenIdle { methods in
            let server = methods.homeserver
            let registers = page == .register
            switch (again, registers, provider) {
            case (true, _, let provider?): client.loginAgainSso(provider: provider)
            case (true, _, nil): client.loginAgainOauth()
            case (false, true, let provider?): client.registerSso(homeserver: server, provider: provider)
            case (false, true, nil): client.registerOauth(homeserver: server)
            case (false, false, let provider?): client.loginSso(homeserver: server, provider: provider)
            case (false, false, nil): client.loginOauth(homeserver: server)
            }
            busy = .browser
        }
    }

    func submit() {
        guard busy == .no else { return }
        notice = nil
        if let server = methods?.homeserver {
            switch page {
            case .welcome: return
            case .logIn: error = logIn(server)
            case .register: error = register(server)
            case .reset: error = reset(server)
            }
        } else {
            error = discover()
        }
        if error == nil { busy = .waiting }
    }

    func registerAtSuggested() {
        guard busy == .no else { return }
        homeserver = suggestedHomeserver
        page = .register
        submit()
    }

    private func whenIdle(_ act: (LoginMethods) -> Void) {
        guard let methods, busy == .no else { return }
        error = nil
        act(methods)
    }

    private func discover() -> String? {
        let typed = homeserver.trimmingCharacters(in: .whitespacesAndNewlines)
        if typed.isEmpty { return "Fill in the homeserver." }
        client.discoverLogin(homeserver: typed)
        return nil
    }

    private func logIn(_ server: String) -> String? {
        let name = user.trimmingCharacters(in: .whitespacesAndNewlines)
        if again {
            if password.isEmpty { return "Fill in the password." }
            client.loginAgain(password: password)
            return nil
        }
        if name.isEmpty || password.isEmpty { return "Fill in the username or email address, and the password." }
        client.login(homeserver: server, user: name, password: password)
        return nil
    }

    private func newPasswordProblem() -> String? {
        if password.isEmpty { return "Fill in a password." }
        return password == repeated ? nil : passwordsDiffer
    }

    private func register(_ server: String) -> String? {
        let name = user.trimmingCharacters(in: .whitespacesAndNewlines)
        if name.isEmpty { return "Pick a username." }
        if let problem = newPasswordProblem() { return problem }
        client.register(homeserver: server, user: name, password: password)
        return nil
    }

    private func reset(_ server: String) -> String? {
        let address = email.trimmingCharacters(in: .whitespacesAndNewlines)
        if address.isEmpty { return "Fill in the email address." }
        if let problem = newPasswordProblem() { return problem }
        client.resetPassword(homeserver: server, email: address, newPassword: password, logOutDevices: logOutDevices)
        return nil
    }
}
