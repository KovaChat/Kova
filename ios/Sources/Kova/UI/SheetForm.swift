import SwiftUI

struct SheetForm<Content: View>: View {
    let accept: String
    let hint: String?
    let danger: Bool
    let enabled: Bool
    let error: String?
    let onAccept: () -> Void
    @ViewBuilder let content: () -> Content

    init(
        _ accept: String,
        hint: String? = nil,
        danger: Bool = false,
        enabled: Bool = true,
        error: String? = nil,
        onAccept: @escaping () -> Void,
        @ViewBuilder content: @escaping () -> Content
    ) {
        self.accept = accept
        self.hint = hint
        self.danger = danger
        self.enabled = enabled
        self.error = error
        self.onAccept = onAccept
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.fieldPadding) {
            if let hint { KovaText(hint, style: .label, color: Palette.muted) }
            content()
            if let error { KovaText(error, style: .label, color: Palette.error) }
            KovaButton(accept, kind: danger ? .danger : .primary, enabled: enabled, wide: true, onClick: onAccept)
                .padding(.top, Sizes.gap)
        }
        .padding(Sizes.gap)
    }
}
