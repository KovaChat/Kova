import KovaCore
import SwiftUI

private let keyFile = "kova-keys.txt"
let resetWarning =
    "Only do this if you have no other device and no recovery key. Messages you can't read now stay unreadable for good, and people you talk to need to verify you again."

struct EncryptionPage: View {
    let state: AppState
    let back: () -> Void
    @State private var place = KeyPlace.actions
    @State private var adding = false

    var body: some View {
        let model = state.settings
        let client = state.client
        let locked = model.recovery == .incomplete || model.recovery == .unverified
        SettingsPage(
            "Encryption",
            hint: "Keep your encrypted messages readable on every device you log in to.",
            onBack: back
        ) {
            SettingsGroup("Status") { StatusRows(model: model, locked: locked) }
            SettingsGroup("Actions") {
                let shown = model.recoveryKey != nil && place == .actions
                let verifies = model.devices?.first(where: \.current)?.verified == false || locked
                RecoveryActions(state: state, place: $place)
                if model.recovery == .enabled, model.keySaved == false, !shown {
                    if adding {
                        UnlockField(state: state, accept: "Add")
                    } else {
                        ActionRow(
                            "Add your recovery key",
                            detail: "This device doesn't have it yet. Kova needs it to sync your drafts. Another device shows it in the same place.",
                            action: "Add",
                            primary: true
                        ) { adding = true }
                    }
                }
                if verifies {
                    ActionRow(
                        "Verify this device",
                        detail: "Unlock your messages without a key by scanning a code or comparing emoji with another device where you are logged in.",
                        action: "Verify"
                    ) { client.security(command: .verifyOwnDevice(value: nil)) }
                }
                if shown { RecoveryKeyField(state: state) }
                if model.keySaved == true, !shown {
                    ActionRow(
                        "Show recovery key",
                        detail: "Shows the key saved on this phone, so you can copy it somewhere safe.",
                        action: "Show"
                    ) {
                        place = .actions
                        client.security(command: .showRecoveryKey)
                    }
                }
            }
            MessageKeys(state: state, place: $place)
            SettingsGroup("Advanced") {
                if let on = model.verifiedOnly {
                    SwitchRow(
                        "Only send to verified devices",
                        on: on,
                        detail: "Encrypted messages only go to devices their owner has verified. Turn this off if you need to reach an old app or a bot. Kova reconnects when you change it."
                    ) { client.security(command: .setVerifiedOnly(value: $0)) }
                }
                if model.recovery == .enabled {
                    ActionRow(
                        "Change recovery key",
                        detail: "Makes a new key and saves it on this phone. The old key stops working.",
                        action: model.makingKey ? "Working" : "Change"
                    ) {
                        place = .advanced
                        model.makeKey(.changeRecoveryKey)
                    }
                }
                if place == .advanced { RecoveryKeyField(state: state) }
                ActionRow(
                    "Reset encryption",
                    detail: "Last resort when you have no other device and no recovery key. Messages you could not read before stay unreadable.",
                    action: "Reset",
                    danger: true
                ) {
                    state.show(
                        .confirm(
                            title: "Reset encryption?",
                            accept: "Reset encryption",
                            hint: resetWarning,
                            danger: true,
                            onAccept: {
                                place = .advanced
                                model.makeKey(.resetEncryption(password: nil))
                            }
                        )
                    )
                }
            }
        }
        .onAppear { model.keyInPage = true }
        .onDisappear {
            model.keyInPage = false
            model.recoveryKey = nil
        }
    }
}

private struct StatusRows: View {
    let model: SettingsModel
    let locked: Bool

    var body: some View {
        let known = model.recovery != .unknown
        Status(
            title: "This device",
            good: model.devices?.first(where: \.current)?.verified,
            yes: "Verified",
            no: "Not verified"
        )
        Status(title: "Cross-signing", good: known ? !locked : nil, yes: "Ready", no: "Locked on this device")
        Status(
            title: "Recovery",
            good: known ? model.recovery == .enabled : nil,
            yes: "Set up",
            no: missingRecovery
        )
        Status(title: "Recovery key on this phone", good: model.keySaved, yes: "Saved", no: "Not saved")
        Status(title: "Key backup", good: model.keyBackup, yes: "On", no: "Off")
    }
}

private extension StatusRows {
    var missingRecovery: String {
        switch model.recovery {
        case .incomplete: "Set up, needs your key here"
        case .unfinished: "Not fully saved"
        default: "Not set up"
        }
    }
}

private struct Status: View {
    let title: String
    let good: Bool?
    let yes: String
    let no: String

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .firstTextBaseline, spacing: Sizes.padding) {
                KovaText(title)
                Spacer(minLength: 0)
                value
            }
            VStack(alignment: .leading, spacing: 0) {
                KovaText(title)
                value
            }
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .padding(.vertical, Sizes.gap)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    private var value: some View {
        KovaText(
            good.map { $0 ? yes : no } ?? "Checking",
            style: .label,
            color: good == false ? Palette.error : Palette.textSecondary
        )
    }
}

private struct RecoveryActions: View {
    let state: AppState
    @Binding var place: KeyPlace
    @State private var unlocking = false

    var body: some View {
        switch state.settings.recovery {
        case .incomplete:
            if unlocking { UnlockField(state: state) }
            else { ActionRow(
                "Unlock with your recovery key",
                detail: "Enter the key you saved when you set up recovery. It is then kept on this phone so this device unlocks by itself.",
                action: "Unlock",
                primary: true
            ) { unlocking = true } }
        case .disabled:
            ActionRow(
                "Set up recovery",
                detail: "Makes a recovery key so you can read your messages on new devices. The key is kept on this phone.",
                action: "Set up",
                primary: true
            ) {
                place = .actions
                state.client.enableRecovery()
            }
        case .unfinished:
            ActionRow(
                "Finish setting up recovery",
                detail: "This device can read your messages, but your key backup is not fully saved in recovery. This saves it again with a new recovery key.",
                action: state.settings.makingKey ? "Working" : "Finish",
                primary: true
            ) {
                place = .actions
                state.settings.makeKey(.changeRecoveryKey)
            }
        default: EmptyView()
        }
    }
}

private struct MessageKeys: View {
    let state: AppState
    @Binding var place: KeyPlace
    @State private var importing = false

    var body: some View {
        let client = state.client
        let on = state.settings.keyBackup == true
        SettingsGroup("Message keys") {
            ActionRow(
                "Key backup",
                detail: "Keeps your message keys on your homeserver, encrypted, so new devices can read older messages.",
                action: on ? "Turn off" : "Turn on",
                danger: on
            ) {
                if on {
                    state.show(
                        .confirm(
                            title: "Turn off key backup?",
                            accept: "Turn off",
                            hint: "The backup is deleted from your homeserver. New devices can't read your older messages without it.",
                            danger: true,
                            onAccept: { client.security(command: .setKeyBackup(value: false)) }
                        )
                    )
                } else {
                    place = .messageKeys
                    client.security(command: .setKeyBackup(value: true))
                }
            }
            if place == .messageKeys { RecoveryKeyField(state: state) }
            ActionRow(
                "Export keys",
                detail: "Saves your message keys to a file, protected with a passphrase.",
                action: "Export"
            ) { state.show(.asked(exportForm)) }
            ActionRow(
                "Import keys",
                detail: "Reads a key file from Kova, Element or another Matrix app.",
                action: "Import"
            ) { importing = true }
        }
        .uploadImporter($importing) { paths in
            guard let path = paths.first else { return }
            state.show(
                .asked(
                    AskedForm(
                        title: "Import keys",
                        hint: "Enter the passphrase the file was saved with.",
                        accept: "Import",
                        inputs: [FormInput(label: "Passphrase", secret: true)]
                    ) { values, _ in
                        client.security(command: .importKeys(path: path, passphrase: values[0]))
                    }
                )
            )
        }
    }

    private var exportForm: AskedForm {
        AskedForm(
            title: "Export your keys",
            hint: "The file can decrypt your messages. The passphrase protects it, and you need it to import the file.",
            accept: "Choose where to save",
            inputs: [
                FormInput(label: "Passphrase", secret: true),
                FormInput(label: "Passphrase again", secret: true),
            ],
            repeats: true
        ) { values, _ in export(values[0]) }
    }

    private func export(_ passphrase: String) {
        guard let folder = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first else {
            state.toasts.error("Couldn't save the file. Check the free space of your phone.")
            return
        }
        let file = folder.appendingPathComponent(keyFile)
        try? FileManager.default.removeItem(at: file)
        let toasts = state.toasts
        state.settings.onKeysExported = {
            Task {
                let saved = await exportFile(file)
                try? FileManager.default.removeItem(at: file)
                switch saved {
                case .done: toasts.info("Your keys are saved. Keep the file and its passphrase safe.")
                case .failed, .denied:
                    toasts.error("Couldn't save the file. Check the free space of your phone.")
                case .cancelled: break
                }
            }
        }
        state.client.security(command: .exportKeys(path: file.path, passphrase: passphrase))
    }
}
