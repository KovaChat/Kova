import SwiftUI

enum Keyboards {
    case url, email, phone, name, number, search, sentences

    var type: UIKeyboardType {
        switch self {
        case .url: .URL
        case .email: .emailAddress
        case .phone: .phonePad
        case .name: .asciiCapable
        case .number: .numbersAndPunctuation
        case .search: .default
        case .sentences: .default
        }
    }

    var plain: Bool { self != .sentences && self != .search }
}

struct Field<Trailing: View>: View {
    @Binding var text: String
    let placeholder: String
    let keyboard: Keyboards
    let lines: ClosedRange<Int>
    let icon: Icon?
    let enabled: Bool
    let focused: Bool
    let onDone: (() -> Void)?
    let trailing: Trailing
    @FocusState private var active: Bool

    init(
        text: Binding<String>,
        _ placeholder: String,
        keyboard: Keyboards = .sentences,
        lines: ClosedRange<Int> = 1...1,
        icon: Icon? = nil,
        enabled: Bool = true,
        focused: Bool = false,
        onDone: (() -> Void)? = nil,
        @ViewBuilder trailing: () -> Trailing = { EmptyView() }
    ) {
        _text = text
        self.placeholder = placeholder
        self.keyboard = keyboard
        self.lines = lines
        self.icon = icon
        self.enabled = enabled
        self.focused = focused
        self.onDone = onDone
        self.trailing = trailing()
    }

    private var several: Bool { lines.upperBound > 1 }

    var body: some View {
        FieldFrame(icon: icon) {
            TextField(
                "",
                text: $text,
                prompt: Text(verbatim: placeholder).foregroundStyle(Palette.dim),
                axis: several ? .vertical : .horizontal
            )
            .lineLimit(lines)
            .keyboardType(keyboard.type)
            .textInputAutocapitalization(keyboard.plain ? .never : .sentences)
            .autocorrectionDisabled(keyboard.plain)
            .submitLabel(onDone == nil ? .return : keyboard == .search ? .search : .go)
            .onSubmit { onDone?() }
            .focused($active)
            .accessibilityLabel(placeholder)
        } trailing: {
            trailing
        }
        .disabled(!enabled)
        .onTapGesture { active = true }
        .onAppear { if focused { active = true } }
    }
}

struct SecretField: View {
    @Binding var text: String
    let placeholder: String
    var onDone: (() -> Void)?
    @State private var shown = false

    init(text: Binding<String>, _ placeholder: String, onDone: (() -> Void)? = nil) {
        _text = text
        self.placeholder = placeholder
        self.onDone = onDone
    }

    var body: some View {
        let prompt = Text(verbatim: placeholder).foregroundStyle(Palette.dim)
        FieldFrame(icon: nil) {
            Group {
                if shown {
                    TextField("", text: $text, prompt: prompt)
                } else {
                    SecureField("", text: $text, prompt: prompt)
                }
            }
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .submitLabel(onDone == nil ? .return : .go)
            .onSubmit { onDone?() }
            .accessibilityLabel(placeholder)
        } trailing: {
            IconButton(
                shown ? Icons.eyeOff : Icons.eye,
                shown ? "Hide what you typed" : "Show what you typed"
            ) { shown.toggle() }
        }
    }
}

private struct FieldFrame<Input: View, Trailing: View>: View {
    let icon: Icon?
    @ViewBuilder let input: () -> Input
    @ViewBuilder let trailing: () -> Trailing

    var body: some View {
        HStack(spacing: 0) {
            if let icon {
                Glyph(icon, color: Palette.muted).padding(.trailing, Sizes.gap)
            }
            input()
                .type(.body)
                .tint(Palette.text)
                .padding(.vertical, Sizes.gap)
                .padding(.trailing, Sizes.gap)
                .frame(maxWidth: .infinity, alignment: .leading)
            trailing()
        }
        .padding(.leading, Sizes.fieldPadding)
        .frame(minHeight: Sizes.row)
        .background(Palette.field, in: Shapes.small)
        .contentShape(Rectangle())
    }
}
