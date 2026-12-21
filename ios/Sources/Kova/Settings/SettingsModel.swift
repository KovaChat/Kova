import KovaCore
import SwiftUI

@MainActor @Observable
final class SettingsModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let toasts: Toasts
    var section: SettingsSection?
    var accounts: [AccountInfo] = []
    var active: String?
    private(set) var devices: [Device]?
    private(set) var keySaved: Bool?
    private(set) var keyBackup: Bool?
    private(set) var verifiedOnly: Bool?
    var recovery = RecoveryStatus.unknown
    var recoveryKey: String?
    var keyInPage = false
    var makingKey = false
    var relay: Bool?
    var unlocking = false
    var unlockProblem: String?
    private(set) var details: AccountDetails?
    var protection: StorageProtection?
    private(set) var identity: IdentityServer?
    private(set) var admin: AdminUser?
    let bridges: BridgesModel
    private(set) var emails: [EmailAddress]?
    var loginCode: ShownCode?
    @ObservationIgnored private var wantsCode = false
    private(set) var administers = false
    var policies: Policies?
    var verification: Verification?
    private(set) var qrOffered = false
    var qr: QrLoginEvent?
    @ObservationIgnored var failed: (Problem) -> Void = { _ in }
    @ObservationIgnored var onKeysExported: (() -> Void)?

    init(_ client: Client, _ toasts: Toasts) {
        self.client = client
        self.toasts = toasts
        bridges = BridgesModel(client)
    }

    func account(_ event: AccountEvent) {
        switch event {
        case .details(let value): details = value
        case .passwordChanged: toasts.info("Your password is changed.")
        default: break
        }
    }

    func admin(_ event: AdminEvent) {
        switch event {
        case .status(let value):
            administers = value
            if !value, section == .homeserver { section = nil }
        case .user(let value): admin = value
        case .failed(let value): failed(value)
        }
    }

    func identity(_ event: IdentityEvent) {
        switch event {
        case .server(let value): identity = value
        case .published(let value):
            toasts.info("People can find you with \(contactText(value)) now.")
        case .unpublished(let value):
            toasts.info("\(contactText(value)) is no longer on the identity server.")
        case .emailInvited(_, let email): toasts.info("Invited \(email).")
        case .phoneInvited(_, let phone): toasts.info("Invited \(phone).")
        case .failed(let value): failed(value)
        }
    }

    func emails(_ event: EmailEvent) {
        switch event {
        case .addresses(let value): emails = value
        case .failed(let value): failed(value)
        }
    }

    func bridges(_ event: BridgeEvent) {
        if let problem = bridges.handle(event) { failed(problem) }
    }

    func makeLoginCode() {
        wantsCode = true
        client.security(command: .makeLoginCode)
    }

    func forgetLoginCode() {
        wantsCode = false
        loginCode = nil
    }

    func unlock(_ key: String) {
        guard !key.trimmed.isEmpty, !unlocking else { return }
        unlocking = true
        unlockProblem = nil
        client.recover(key: key.trimmed)
    }

    func makeKey(_ command: SecurityCommand) {
        guard !makingKey else { return }
        makingKey = true
        recoveryKey = nil
        client.security(command: command)
    }

    func recovered(_ problem: Problem?) {
        unlocking = false
        unlockProblem = problem.map { "That key didn't work. Check it and try again. (\($0.message))" }
    }

    func security(_ event: SecurityEvent) {
        switch event {
        case .devices(let value): devices = value
        case .keys(let saved, let backup, let verifiedOnly):
            keySaved = saved
            keyBackup = backup
            self.verifiedOnly = verifiedOnly
        case .savedKey(let value):
            recoveryKey = value
            if value == nil { toasts.error("No recovery key is saved on this phone.") }
        case .qrLoginOffered(let value): qrOffered = value
        case .verification(let value): verificationChanged(value)
        case .signedOut: client.security(command: .loadDevices)
        case .keysExported:
            onKeysExported?()
            onKeysExported = nil
        case .keysImported(let imported, let total):
            toasts.info(
                total == 0 ? "The file has no keys in it."
                    : imported == 0 ? "You already had all the keys in this file."
                    : "Imported \(imported) of \(total) keys."
            )
        case .loginCode(let value):
            guard wantsCode else { return }
            wantsCode = false
            guard UIApplication.shared.applicationState != .background else { return }
            loginCode = ShownCode(code: value.code, until: .now + Double(value.expiresInMs) / 1000)
        case .scanFrame: break
        case .failed(let value):
            makingKey = false
            failed(value)
        }
    }

    private func verificationChanged(_ next: Verification) {
        let known = verification
        if known == nil || known?.id == next.id {
            let ended = next.stage.cancelled && (known == nil || known?.stage.incoming == true)
            verification = ended ? nil : next
        } else if next.stage.incoming || known?.stage == .done || known?.stage.cancelled == true {
            verification = next
        }
    }
}

extension VerificationStage {
    var incoming: Bool {
        if case .incoming = self { true } else { false }
    }

    var cancelled: Bool {
        if case .cancelled = self { true } else { false }
    }
}

func contactText(_ contact: Contact) -> String {
    switch contact.kind {
    case .email: contact.address
    case .phone: "+" + contact.address.drop { $0 == "+" }
    }
}
