import KovaCore
import SwiftUI

private let emojiWidth: CGFloat = 76

struct VerificationPrompt: View {
    let state: AppState
    let verification: Verification

    var body: some View {
        let id = verification.id
        let person = state.people.name(id.userId, localPart(id.userId))
        let title = verification.own ? "Verify your devices" : "Verify \(person) (\(id.userId))"
        switch verification.stage {
        case .incoming(let device):
            Prompt(
                title,
                accept: "Verify",
                hint: verification.own
                    ? "Your other device, \(device ?? "another device"), wants to verify."
                    : "\(person) wants to verify you.",
                cancel: "Decline",
                onAccept: { become(.waiting, .accept(value: id)) },
                onClose: cancel
            )
        case .waiting:
            waiting(
                title,
                verification.own
                    ? "Open your other device and accept the request there."
                    : "Waiting for them to accept the request."
            )
        case .code, .scan:
            CodeStage(title: title, verification: verification, cancel: cancel) { become($1, $0) }
        case .codeScanned:
            Prompt(
                title,
                accept: "Yes",
                hint: "Your code was scanned. Does the other device say that the scan worked?",
                cancel: "No",
                onAccept: { become(.confirmed, .confirm(value: id)) },
                onClose: {
                    become(
                        .cancelled(value: "The scan didn't work, so nothing was verified."),
                        .mismatch(value: id)
                    )
                }
            )
        case .emoji(let emoji):
            Prompt(
                title,
                accept: "They match",
                hint: "Check that the other side shows the same emoji in the same order.",
                cancel: "They don't match",
                onAccept: { become(.confirmed, .confirm(value: id)) },
                onClose: {
                    become(
                        .cancelled(value: "The emoji didn't match, so nothing was verified."),
                        .mismatch(value: id)
                    )
                }
            ) { EmojiRow(emoji: emoji) }
        case .confirmed: waiting(title, "Waiting for the other side to confirm.")
        case .done:
            Prompt(
                title,
                accept: "Done",
                hint: verification.own
                    ? "Your devices are verified. Your encrypted messages unlock in a moment."
                    : "They are verified.",
                plain: true,
                cancel: nil,
                onAccept: close,
                onClose: close
            )
        case .cancelled(let reason):
            Prompt(
                title,
                accept: "Close",
                hint: "Verification didn't finish.",
                plain: true,
                cancel: nil,
                error: reason,
                onAccept: close,
                onClose: close
            )
        }
    }

    private func waiting(_ title: String, _ hint: String) -> some View {
        Prompt(title, accept: "Cancel", hint: hint, plain: true, cancel: nil, onAccept: cancel, onClose: cancel) {
            Spinner().frame(maxWidth: .infinity)
        }
    }

    private func cancel() {
        state.client.security(command: .cancel(value: verification.id))
        state.settings.verification = nil
    }

    private func close() {
        state.client.security(command: .loadDevices)
        state.settings.verification = nil
    }

    private func become(_ stage: VerificationStage, _ command: SecurityCommand) {
        state.client.security(command: command)
        var next = verification
        next.stage = stage
        state.settings.verification = next
    }
}

private struct CodeStage: View {
    let title: String
    let verification: Verification
    let cancel: () -> Void
    let become: (SecurityCommand, VerificationStage) -> Void
    @State private var scanning = false

    var body: some View {
        let id = verification.id
        var image: QrImage?
        if case .code(let value) = verification.stage { image = value }
        return Prompt(
            title,
            accept: "Compare emoji",
            hint: scanning ? "Show the code on the other device, then scan it here."
                : image != nil ? "Scan this code with the other device."
                : "Scan the code of the other device, or compare emoji.",
            onAccept: { become(.useEmoji(value: id), .waiting) },
            onClose: cancel
        ) {
            VStack(spacing: Sizes.fieldPadding) {
                if scanning {
                    Scanner { become(.scanCode(id: id, code: $0), .confirmed) }
                } else if let image {
                    QrCode(image: image)
                }
                if verification.canScan {
                    KovaButton(scanning ? "Show my code" : "Scan their code") { scanning.toggle() }
                }
            }
            .frame(maxWidth: .infinity)
        }
    }
}

private struct EmojiRow: View {
    let emoji: [SasEmoji]

    var body: some View {
        LazyVGrid(
            columns: [GridItem(.adaptive(minimum: emojiWidth, maximum: emojiWidth), spacing: 0)],
            spacing: Sizes.gap
        ) {
            ForEach(Array(emoji.enumerated()), id: \.offset) { _, item in
                VStack(spacing: 0) {
                    KovaText(item.symbol, style: .page)
                    KovaText(item.name, style: .small, color: Palette.textSecondary, align: .center)
                }
                .frame(width: emojiWidth)
                .accessibilityElement(children: .combine)
            }
        }
    }
}
