import KovaCore
import Testing
@testable import Kova

private final class RecordingClient: Client, @unchecked Sendable {
    var calls: [String] = []

    init() { super.init(noHandle: NoHandle()) }

    required init(unsafeFromHandle handle: UInt64) { super.init(unsafeFromHandle: handle) }

    override func register(homeserver: String, user: String, password: String) { calls.append("register") }
    override func login(homeserver: String, user: String, password: String) { calls.append("login") }
    override func discoverLogin(homeserver: String) { calls.append("discoverLogin") }
    override func cancelLogin() { calls.append("cancelLogin") }
    override func loadLoginIcon(homeserver: String, icon: MediaRef) { calls.append("loadLoginIcon") }
    override func resetPassword(homeserver: String, email: String, newPassword: String, logOutDevices: Bool) {
        calls.append("resetPassword")
    }
}

@MainActor
struct LoginStateTests {
    private let client = RecordingClient()
    private let methods = LoginMethods(
        homeserver: "localhost", password: true, oauth: false, deviceCode: false, qrCode: false,
        ssoPreferred: false, registration: true, providers: []
    )

    @Test func differentPasswordsAreNeverSent() {
        let state = LoginState(client)
        state.knowMatrix()
        state.discovered(methods)
        state.show(.register)
        state.user = "alice"
        state.password = "one"
        state.repeated = "two"
        state.submit()
        #expect(state.error == "The two passwords are not the same.")
        state.repeated = "one"
        state.submit()
        state.submit()
        #expect(client.calls == ["register"])
    }

    @Test func theSuggestedHomeserverOpensRegistrationOnlyIfItTakesNewAccounts() {
        let state = LoginState(client)
        state.registerAtSuggested()
        #expect(client.calls == ["discoverLogin"])
        #expect(state.homeserver == suggestedHomeserver)
        state.discovered(methods)
        #expect(state.page == .register)
        state.changeHomeserver()
        state.registerAtSuggested()
        var closed = methods
        closed.registration = false
        state.discovered(closed)
        #expect(state.page == .logIn)
        #expect(state.error == "localhost takes no new accounts right now. Try another homeserver.")
    }

    @Test func aFailedSuggestionCanBeTriedAgainOrLeft() {
        let state = LoginState(client)
        state.registerAtSuggested()
        state.failed("Offline")
        state.submit()
        #expect(client.calls == ["discoverLogin", "discoverLogin"])
        #expect(state.page == .register)
        state.back()
        #expect(state.page == .welcome)
        state.discovered(methods)
        #expect(state.methods == nil)
    }

    @Test func backFromTheSuggestedRegistrationOpensTheWelcomePage() {
        let state = LoginState(client)
        state.registerAtSuggested()
        var suggested = methods
        suggested.homeserver = suggestedHomeserver
        state.discovered(suggested)
        state.back()
        #expect(state.page == .welcome)
        #expect(state.methods == nil)
    }

    @Test func backLeavesOneStepAtATime() {
        let state = LoginState(client)
        state.knowMatrix()
        state.discovered(methods)
        state.show(.reset)
        state.back()
        #expect(state.page == .logIn)
        #expect(state.methods == methods)
        state.back()
        #expect(state.page == .logIn)
        #expect(state.methods == nil)
        state.back()
        #expect(state.page == .welcome)
    }
}
