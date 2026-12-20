import SwiftUI

private let promptWidth: CGFloat = 440

struct Prompt<Content: View>: View {
    let title: String
    let accept: String
    var hint: String?
    var danger = false
    var plain = false
    var enabled = true
    var cancel: String? = "Cancel"
    var error: String?
    let onAccept: () -> Void
    let onClose: () -> Void
    @ViewBuilder let content: () -> Content

    init(
        _ title: String,
        accept: String,
        hint: String? = nil,
        danger: Bool = false,
        plain: Bool = false,
        enabled: Bool = true,
        cancel: String? = "Cancel",
        error: String? = nil,
        onAccept: @escaping () -> Void,
        onClose: @escaping () -> Void,
        @ViewBuilder content: @escaping () -> Content = { EmptyView() }
    ) {
        self.title = title
        self.accept = accept
        self.hint = hint
        self.danger = danger
        self.plain = plain
        self.enabled = enabled
        self.cancel = cancel
        self.error = error
        self.onAccept = onAccept
        self.onClose = onClose
        self.content = content
    }

    var body: some View {
        Portal {
            Dialog(onClose: onClose) {
                VStack(alignment: .leading, spacing: Sizes.fieldPadding) {
                    KovaText(title, style: .title).accessibilityAddTraits(.isHeader)
                    if let hint { KovaText(hint, style: .label) }
                    content()
                    if let error { KovaText(error, style: .label, color: Palette.error) }
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: Sizes.gap) { buttons }
                        VStack(alignment: .trailing, spacing: Sizes.gap) { buttons }
                    }
                    .frame(maxWidth: .infinity, alignment: .trailing)
                }
            }
        }
    }

    @ViewBuilder private var buttons: some View {
        if let cancel { KovaButton(cancel, kind: .quiet, onClick: onClose) }
        KovaButton(
            accept,
            kind: danger ? .danger : plain ? .plain : .primary,
            enabled: enabled,
            onClick: onAccept
        )
    }
}

private struct Dialog<Content: View>: View {
    let onClose: () -> Void
    @ViewBuilder let content: () -> Content
    @State private var height: CGFloat = 0
    @State private var shown = false

    var body: some View {
        ZStack {
            Palette.scrim.ignoresSafeArea().onTapGesture(perform: onClose)
            ScrollView {
                content()
                    .padding(Sizes.padding)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
            }
            .scrollBounceBehavior(.basedOnSize)
            .frame(maxWidth: promptWidth, maxHeight: height)
            .background(Palette.surface, in: Shapes.panel)
            .overlay { Shapes.panel.strokeBorder(Palette.popoverLine, lineWidth: Sizes.line) }
            .padding(Sizes.padding)
        }
        .opacity(shown ? 1 : 0)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, onClose)
        .onAppear { withAnimation(Motion.prompt) { shown = true } }
    }
}
