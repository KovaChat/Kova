import KovaCore
import SwiftUI

struct UnlockPrompt: View {
    let state: AppState
    let onClosed: () -> Void
    @State private var key = ""

    var body: some View {
        let model = state.settings
        Prompt(
            "Unlock encrypted messages",
            accept: model.unlocking ? "Unlocking" : "Unlock",
            hint: "Enter the recovery key you saved when you set up encryption.",
            enabled: !model.unlocking,
            error: model.unlockProblem,
            onAccept: unlock,
            onClose: onClosed
        ) {
            SecretField(text: $key, "Recovery key", onDone: unlock)
            KovaText(
                "Lost your key? You can also confirm this device from another device where you are logged in, or reset encryption as a last resort.",
                style: .label
            )
            KovaButton("Verify with another device") { verifyOwnDevice(state, then: onClosed) }
            KovaButton("Reset encryption", kind: .danger) { askReset(state) }
        }
    }

    private func unlock() { state.settings.unlock(key) }
}

struct UnverifiedPrompt: View {
    let state: AppState
    let onClosed: () -> Void

    var body: some View {
        Prompt(
            "Verify this device",
            accept: "Verify with another device",
            hint: "Your encrypted messages are locked on this device. Open Kova or another Matrix app on a device where you are already logged in, and confirm this one there. Lost every other device? Reset encryption as a last resort.",
            onAccept: { verifyOwnDevice(state, then: onClosed) },
            onClose: onClosed
        ) {
            KovaButton("Reset encryption", kind: .danger) { askReset(state) }
        }
    }
}

@MainActor
private func verifyOwnDevice(_ state: AppState, then close: () -> Void) {
    close()
    state.client.security(command: .verifyOwnDevice(value: nil))
}

@MainActor
private func askReset(_ state: AppState) {
    state.show(
        .confirm(
            title: "Reset encryption?",
            accept: "Reset encryption",
            hint: resetWarning,
            danger: true,
            onAccept: { state.settings.makeKey(.resetEncryption(password: nil)) }
        )
    )
}

struct RecoveryKeyPrompt: View {
    let state: AppState
    let key: String

    var body: some View {
        let close = { state.settings.recoveryKey = nil }
        Prompt(
            "Save your recovery key",
            accept: "Done",
            hint: "You need this key to read encrypted messages on a new device. Keep it somewhere safe.",
            cancel: nil,
            onAccept: close,
            onClose: close
        ) {
            KovaText(key, style: .code, color: Palette.textBright).textSelection(.enabled)
            KovaButton("Copy", icon: Icons.copy) { state.copy(key) }
        }
    }
}
