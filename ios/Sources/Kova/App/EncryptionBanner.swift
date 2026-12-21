import KovaCore
import SwiftUI

extension AppState {
    func openEncryption() {
        switch settings.recovery {
        case .incomplete: show(.unlock)
        case .unverified: show(.unverified)
        case .disabled: client.enableRecovery()
        case .enabled, .unfinished, .unknown: break
        }
    }

    func recoveryChanged() {
        let recovery = settings.recovery
        if recovery == .enabled, case .unlock = overlay?.kind { overlay = nil }
        guard !encryptionPrompted, recovery == .incomplete || recovery == .unverified else { return }
        let busy = overlay != nil || auth != nil || settings.verification != nil || settings.qr != nil
            || settings.bridges.opened != nil
            || settings.recoveryKey != nil
        guard !busy else { return }
        encryptionPrompted = true
        openEncryption()
    }
}

struct EncryptionBanner: View {
    let state: AppState

    var body: some View {
        if let shown {
            HStack(alignment: .top, spacing: Sizes.fieldPadding) {
                Glyph(shown.icon, color: Palette.onAccent)
                VStack(alignment: .leading, spacing: Sizes.gap) {
                    KovaText(shown.text, color: Palette.onAccent)
                    Line(shown.action, style: .body.with(face: .medium), color: Palette.textBright)
                        .padding(.horizontal, Sizes.fieldPadding)
                        .padding(.vertical, Sizes.gap)
                        .background(Palette.background, in: Shapes.small)
                        .pressable { state.openEncryption() }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, Sizes.padding)
            .padding(.vertical, Sizes.gap)
            .background(shown.color.ignoresSafeArea(edges: .top))
        }
    }

    private var shown: (color: Color, icon: Icon, text: String, action: String)? {
        switch state.settings.recovery {
        case .incomplete: (
            Palette.error,
            Icons.shieldAlert,
            "This device can't read your encrypted messages yet. Messages may look broken until you unlock them.",
            "Unlock messages"
        )
        case .unverified: (
            Palette.error,
            Icons.shieldAlert,
            "This device isn't verified, so it can't read your encrypted messages. Messages may look broken until you verify it.",
            "Verify this device"
        )
        case .disabled: (
            Palette.idle,
            Icons.shieldLock,
            "Recovery isn't set up. If you lose this device, you lose your encrypted messages.",
            "Set up recovery"
        )
        case .enabled, .unfinished, .unknown: nil
        }
    }
}
