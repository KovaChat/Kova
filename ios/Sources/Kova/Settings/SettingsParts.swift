import SwiftUI

extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
}

struct SettingsPage<Content: View, Actions: View>: View {
    let title: String
    let hint: String?
    let onBack: () -> Void
    let actions: Actions
    @ViewBuilder let content: () -> Content

    init(
        _ title: String,
        hint: String?,
        onBack: @escaping () -> Void,
        @ViewBuilder actions: () -> Actions = { EmptyView() },
        @ViewBuilder content: @escaping () -> Content
    ) {
        self.title = title
        self.hint = hint
        self.onBack = onBack
        self.actions = actions()
        self.content = content
    }

    var body: some View {
        VStack(spacing: 0) {
            Header(title, back: onBack, actions: { actions })
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if let hint { Note(hint) }
                    content()
                }
                .frame(maxWidth: Sizes.pageWidth, alignment: .leading)
                .padding(Sizes.gap)
                .frame(maxWidth: .infinity)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Palette.background.ignoresSafeArea())
    }
}

struct SettingsGroup<Content: View>: View {
    let title: String
    @ViewBuilder let content: () -> Content

    init(_ title: String, @ViewBuilder content: @escaping () -> Content) {
        self.title = title
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SectionLabel(title)
            content()
        }
    }
}

struct ActionRow: View {
    let title: String
    let detail: String?
    let action: String
    var danger = false
    var primary = false
    let onClick: () -> Void

    init(
        _ title: String,
        detail: String?,
        action: String,
        danger: Bool = false,
        primary: Bool = false,
        onClick: @escaping () -> Void
    ) {
        self.title = title
        self.detail = detail
        self.action = action
        self.danger = danger
        self.primary = primary
        self.onClick = onClick
    }

    var body: some View {
        ListRow(title, detail: detail, titleLines: 2, trailing: {
            KovaButton(action, kind: danger ? .danger : primary ? .primary : .plain, onClick: onClick)
        })
    }
}

struct FormInput {
    let label: String
    var secret = false
    var given = ""
}

struct AskedForm {
    let title: String
    let hint: String
    let accept: String
    var inputs: [FormInput] = []
    var option: String?
    var danger = false
    var repeats = false
    let onAccept: (_ values: [String], _ option: Bool) -> Void

    var guarded: Bool { danger || inputs.contains(where: \.secret) }
}

struct FormPrompt: View {
    let form: AskedForm
    let onClosed: () -> Void

    var body: some View {
        if form.guarded {
            AskedFields(form: form) { act in
                onClosed()
                act()
            } frame: { fields, problem, accept in
                Prompt(
                    form.title,
                    accept: form.accept,
                    hint: form.hint,
                    danger: form.danger,
                    error: problem,
                    onAccept: accept,
                    onClose: onClosed
                ) { fields }
            }
        } else {
            Sheet(title: form.title, onClosed: onClosed) { sheet in
                FormStep(form: form) { sheet.close(then: $0) }
            }
        }
    }
}

struct FormStep: View {
    let form: AskedForm
    let onDone: (@escaping () -> Void) -> Void

    var body: some View {
        AskedFields(form: form, onDone: onDone) { fields, problem, accept in
            SheetForm(form.accept, hint: form.hint, error: problem, onAccept: accept) { fields }
        }
    }
}

private struct AskedFields<Shown: View>: View {
    let form: AskedForm
    let onDone: (@escaping () -> Void) -> Void
    @ViewBuilder let frame: (AnyView, String?, @escaping () -> Void) -> Shown
    @State private var fields: [String]
    @State private var option = false
    @State private var problem: String?

    init(
        form: AskedForm,
        onDone: @escaping (@escaping () -> Void) -> Void,
        @ViewBuilder frame: @escaping (AnyView, String?, @escaping () -> Void) -> Shown
    ) {
        self.form = form
        self.onDone = onDone
        self.frame = frame
        _fields = State(initialValue: form.inputs.map(\.given))
    }

    var body: some View { frame(AnyView(inputs), problem, accept) }

    @ViewBuilder private var inputs: some View {
        ForEach(Array(form.inputs.enumerated()), id: \.offset) { index, input in
            let done: (() -> Void)? = index == form.inputs.count - 1 ? accept : nil
            if input.secret {
                SecretField(text: $fields[index], input.label, onDone: done)
            } else {
                Field(text: $fields[index], input.label, keyboard: .url, onDone: done)
            }
        }
        if let label = form.option {
            SwitchRow(label, on: option) { option = $0 }
        }
    }

    private func accept() {
        let values = form.inputs.enumerated().map { index, input in
            input.secret ? fields[index] : fields[index].trimmed
        }
        if values.contains(where: \.isEmpty) {
            problem = "Fill this in first."
        } else if form.repeats, values.count > 1, values[0] != values[1] {
            problem = "The two entries are not the same."
        } else {
            onDone { form.onAccept(values, option) }
        }
    }
}
