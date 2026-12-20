import SwiftUI

private let details = URL(string: "https://kova.alessiodam.dev/privacy/#problem-reports")
private let labelWidth: CGFloat = 80

struct ReportQuestion: View {
    let onAnswer: (Bool) -> Void
    @Environment(\.openURL) private var openURL

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Sizes.padding) {
                Wordmark()
                KovaText("Help make Kova better?", style: .page).accessibilityAddTraits(.isHeader)
                KovaText("When Kova crashes, freezes or can't do something, it can send an anonymous report. That helps the development of Kova by a LOT, because without it nobody knows what went wrong.")
                fact("Sent", "What went wrong and where in the code, the version of Kova, the version of your system, and the model of your phone.")
                fact("Never sent", "Your messages, names, rooms, files and account.")
                KovaText("Reports go to our own server, not to an analytics company. You can change your mind in the settings under Privacy.")
                TextLink("Read exactly what is sent") { if let details { openURL(details) } }
                VStack(spacing: Sizes.gap) {
                    KovaButton("Share reports", kind: .primary, wide: true) { onAnswer(true) }
                    KovaButton("No thanks", wide: true) { onAnswer(false) }
                }
            }
            .frame(maxWidth: Sizes.pageWidth, alignment: .leading)
            .padding(Sizes.padding)
            .frame(maxWidth: .infinity)
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(Palette.background.ignoresSafeArea())
    }

    private func fact(_ label: String, _ value: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
            KovaText(label, color: Palette.muted).frame(width: labelWidth, alignment: .leading)
            KovaText(value).frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
    }
}
