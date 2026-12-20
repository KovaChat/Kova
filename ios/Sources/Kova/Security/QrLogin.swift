import KovaCore
import SwiftUI

private let codeSize: CGFloat = 280

struct QrCode: View {
    let image: QrImage

    var body: some View {
        let width = max(Int(image.width), 1)
        Canvas { context, size in
            let cell = size.width / CGFloat(width)
            for (index, dark) in image.dark.enumerated() where dark {
                let spot = CGRect(
                    x: CGFloat(index % width) * cell,
                    y: CGFloat(index / width) * cell,
                    width: cell + 1,
                    height: cell + 1
                )
                context.fill(Path(spot), with: .color(Palette.background))
            }
        }
        .aspectRatio(1, contentMode: .fit)
        .padding(Sizes.padding)
        .background(Palette.textBright, in: Shapes.small)
        .frame(maxWidth: codeSize)
        .accessibilityElement()
        .accessibilityLabel("QR code")
    }
}

private struct Words {
    let title: String
    let hint: String
}

private func words(_ step: QrLoginEvent, _ joins: Bool) -> Words {
    switch step {
    case .code:
        joins
            ? Words(
                title: "Log in with another device",
                hint: "On a device where you are logged in, open its settings, choose to link a new device and scan this code."
            )
            : Words(
                title: "Log in on another device",
                hint: "Open Kova or Element X on the new device, choose to log in with a QR code and scan this code."
            )
    case .enterCheckCode:
        Words(
            title: "Enter the number",
            hint: "The other device shows two digits. They prove that nobody is between the two."
        )
    case .showCheckCode: Words(title: "Compare the number", hint: "Enter these two digits on the other device.")
    case .approve:
        Words(
            title: "Approve in your browser",
            hint: "Your homeserver asks if the new device may log in. If the page wants a code, enter the one the new device shows."
        )
    case .userCode:
        Words(
            title: "Approve on the other device",
            hint: "A page opens in the browser there. Enter this code if it asks for one."
        )
    case .movingKeys: Words(title: "Connecting", hint: "Keep both devices open. This takes a few seconds.")
    case .done:
        Words(
            title: "The other device is logged in",
            hint: "It is verified and can read your encrypted messages."
        )
    case .failed(let problem): Words(title: "That didn't work", hint: problem.message)
    }
}

struct QrLoginPrompt: View {
    let state: AppState
    let event: QrLoginEvent
    let loggingIn: Bool
    @State private var input = ""

    private var asks: Bool {
        if case .approve = event { return true }
        return event == .enterCheckCode
    }

    private var ended: Bool {
        if case .failed = event { return true }
        return event == .done
    }

    var body: some View {
        let shown = words(event, loggingIn)
        Prompt(
            shown.title,
            accept: asks ? "Continue" : ended ? "Close" : "Cancel",
            hint: shown.hint,
            plain: !asks,
            cancel: asks ? "Cancel" : nil,
            onAccept: accept,
            onClose: close
        ) {
            VStack(spacing: Sizes.gap) {
                switch event {
                case .code(let image): QrCode(image: image)
                case .enterCheckCode: Field(text: $input, "00", keyboard: .number)
                case .showCheckCode(let digits): KovaText(digits, style: .page)
                case .userCode(let code): KovaText(code, style: .page).textSelection(.enabled)
                case .movingKeys: Spinner()
                default: EmptyView()
                }
            }
            .frame(maxWidth: .infinity)
        }
    }

    private func accept() {
        switch event {
        case .enterCheckCode:
            if let digits = UInt8(input.trimmed) { goOn(.enterCheckCode(value: digits)) }
        case .approve: goOn(.continue)
        default: close()
        }
    }

    private func goOn(_ command: QrLoginCommand) {
        state.client.qrLogin(command: command)
        state.settings.qr = .movingKeys
    }

    private func close() {
        let client = state.client
        if !ended {
            if loggingIn { client.cancelLogin() } else { client.qrLogin(command: .cancel) }
        }
        if event == .done { client.security(command: .loadDevices) }
        state.settings.qr = nil
    }
}

struct QrScanPrompt: View {
    let hint: String
    let onCode: (Data) -> Void
    let onClosed: () -> Void

    var body: some View {
        Prompt(
            "Scan a QR code",
            accept: "Cancel",
            hint: hint,
            plain: true,
            cancel: nil,
            onAccept: onClosed,
            onClose: onClosed
        ) {
            Scanner { code in
                onClosed()
                onCode(code)
            }
        }
    }
}
