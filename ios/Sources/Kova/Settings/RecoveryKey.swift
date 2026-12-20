import KovaCore
import SwiftUI

enum KeyPlace { case actions, messageKeys, advanced }

struct RecoveryKeyField: View {
    let state: AppState

    var body: some View {
        if let key = state.settings.recoveryKey {
            VStack(alignment: .leading, spacing: Sizes.gap) {
                KovaText(key, style: .code, color: Palette.textBright)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(Sizes.fieldPadding)
                    .background(Palette.field, in: Shapes.small)
                KovaText(
                    "You need this key to read encrypted messages on a new device. Keep it somewhere safe.",
                    style: .label,
                    color: Palette.muted
                )
                HStack(spacing: Sizes.gap) {
                    KovaButton("Copy", icon: Icons.copy) { state.copy(key) }
                    KovaButton("Hide", kind: .quiet) { state.settings.recoveryKey = nil }
                }
            }
            .padding(.horizontal, Sizes.fieldPadding)
            .padding(.vertical, Sizes.gap)
        }
    }
}

struct UnlockField: View {
    let state: AppState
    var accept = "Unlock"
    @State private var key = ""

    var body: some View {
        let model = state.settings
        VStack(alignment: .leading, spacing: Sizes.gap) {
            SecretField(text: $key, "Recovery key", onDone: unlock)
            if let problem = model.unlockProblem { KovaText(problem, style: .label, color: Palette.error) }
            KovaButton(
                model.unlocking ? "Unlocking encrypted messages" : accept,
                kind: .primary,
                enabled: !model.unlocking && !key.trimmed.isEmpty,
                wide: true,
                onClick: unlock
            )
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .padding(.vertical, Sizes.gap)
    }

    private func unlock() { state.settings.unlock(key) }
}
