import KovaCore
import SwiftUI
import UniformTypeIdentifiers

struct ShownCode {
    let code: String
    let until: Date
}

func codeTimeLeft(_ seconds: TimeInterval) -> String {
    let left = Int(max(seconds, 0))
    return String(format: "Works once, for %d:%02d more.", left / 60, left % 60)
}

struct LoginCodeRows: View {
    let state: AppState
    @Environment(\.scenePhase) private var phase

    var body: some View {
        if let shown = state.settings.loginCode {
            TimelineView(.periodic(from: .now, by: 1)) { now in
                ListRow("Your login code", detail: codeTimeLeft(shown.until.timeIntervalSince(now.date)))
            }
            KovaText(shown.code, style: .code, color: Palette.textBright)
                .textSelection(.enabled)
                // The app switcher takes its picture while the app is not active.
                .opacity(phase == .active ? 1 : 0)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(Sizes.fieldPadding)
                .background(Palette.field, in: Shapes.small)
                .padding(.horizontal, Sizes.fieldPadding)
            HStack(spacing: Sizes.gap) {
                KovaButton("Copy", icon: Icons.copy) { copy(shown) }
                KovaButton("Hide", kind: .quiet) { state.settings.loginCode = nil }
            }
            .padding(Sizes.fieldPadding)
            .task(id: shown.until) {
                try? await Task.sleep(for: .seconds(max(shown.until.timeIntervalSinceNow, 0)))
                if !Task.isCancelled { state.settings.loginCode = nil }
            }
        } else {
            ActionRow(
                "Log in with a one-time code",
                detail: "For another app that asks for a login code or token.",
                action: "Show a code",
                onClick: ask
            )
        }
    }

    private func ask() {
        state.show(
            .confirm(
                title: "Show a login code?",
                accept: "Show the code",
                hint: "Whoever has this code gets into your account. Only enter it in an app you trust, and never send it to anyone.",
                danger: true,
                onAccept: { state.settings.makeLoginCode() }
            )
        )
    }

    private func copy(_ shown: ShownCode) {
        UIPasteboard.general.setItems(
            [[UTType.plainText.identifier: shown.code]],
            options: [.localOnly: true, .expirationDate: shown.until]
        )
    }
}
