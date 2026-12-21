import KovaCore
import SwiftUI

private let secondScreen =
    "A QR code needs a second screen. You can also connect in Kova on a computer, then it works here too."

struct BridgePrompt: View {
    let model: BridgesModel
    let open: OpenBridge
    @State private var input = ""

    private var asks: Bool {
        if case .ask(_, _, let choices, _) = open.step { return choices.isEmpty }
        return false
    }

    private var ended: Bool {
        if case .failed = open.step { return true }
        return open.step == .connected
    }

    private var words: (title: String, hint: String) {
        let name = open.bridge.name
        let connect = "Connect \(name)"
        switch open.step {
        case nil:
            let hints = [open.bridge.warning, "How do you want to log in to \(name)?", secondScreen]
            return (connect, hints.compactMap(\.self).joined(separator: " "))
        case .working: return (connect, "This can take a minute.")
        case .scan(_, let hint), .showCode(_, let hint): return (connect, hint)
        case .ask(let title, let hint, _, _): return (title, hint)
        case .connected: return ("\(name) is connected", "Your chats show up in Kova over the next minutes.")
        case .failed(let reason): return ("That didn't work", reason)
        }
    }

    var body: some View {
        Prompt(
            words.title,
            accept: asks ? "Continue" : ended ? "Close" : "Cancel",
            hint: words.hint.isEmpty ? nil : words.hint,
            plain: !asks && !ended,
            cancel: asks ? "Cancel" : nil,
            onAccept: { if asks { send() } else { model.close() } },
            onClose: model.close
        ) {
            VStack(spacing: Sizes.gap) { content }.frame(maxWidth: .infinity)
        }
        .onChange(of: open.step) { _, _ in input = "" }
    }

    @ViewBuilder private var content: some View {
        switch open.step {
        case nil:
            ForEach(open.bridge.methods, id: \.id) { method in
                KovaButton(method.label, kind: .primary, wide: true) { model.connect(method.id) }
            }
        case .working: Spinner()
        case .scan(let image, _): QrCode(image: image)
        case .showCode(let code, _): KovaText(code, style: .page).textSelection(.enabled)
        case .ask(_, _, let choices, let secret):
            if !choices.isEmpty {
                ForEach(choices, id: \.value) { choice in
                    KovaButton(choice.label, wide: true) { model.answer(choice.value) }
                }
            } else if secret {
                SecretField(text: $input, "Your answer", onDone: send)
            } else {
                Field(text: $input, "Your answer", keyboard: .name, onDone: send)
            }
        case .connected, .failed: EmptyView()
        }
    }

    private func send() { model.answer(input) }
}
