import SwiftUI

private let sponsors = "https://github.com/sponsors/alessiodam"
private let koFi = "https://ko-fi.com/alessiodam"
private let cardMinWidth: CGFloat = 220
private let markSize: CGFloat = 40

struct SupportPage: View {
    let state: AppState
    let back: () -> Void
    @State private var room: CGFloat = 0

    var body: some View {
        SettingsPage(
            "Support Kova",
            hint: "Kova is free, open source and has no ads or trackers. Donations keep it that way.",
            onBack: back
        ) {
            VStack(alignment: .leading, spacing: Sizes.fieldPadding) {
                intro
                if room >= cardMinWidth * 2 + Sizes.fieldPadding {
                    HStack(alignment: .top, spacing: Sizes.fieldPadding) { ways }
                } else {
                    ways
                }
            }
            .measuringRoom($room)
            .padding(.top, Sizes.gap)
            SettingsGroup("Where the money goes") {
                ListRow("Servers", detail: "The push server for phones, the call server and the website.")
                ListRow("Time", detail: "More features, faster fixes and support for more platforms.")
            }
            SettingsGroup("Other ways to help") {
                ProblemReportsRow(state: state)
                ActionRow("Report a bug", detail: "Tell us what went wrong, so it gets fixed.", action: "Report a bug") {
                    state.openLink(kovaNewBug)
                }
                ActionRow("Star Kova on GitHub", detail: "It helps other people find Kova.", action: "Open GitHub") {
                    state.openLink(kovaSource)
                }
            }
        }
    }

    private var intro: some View {
        HStack(spacing: Sizes.padding) {
            KovaMark(size: markSize)
            VStack(alignment: .leading, spacing: Sizes.gap / 2) {
                KovaText("Thank you for using Kova", style: .strong)
                KovaText("Every donation, big or small, goes into Kova and helps it grow.", color: Palette.textSecondary)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(Sizes.padding)
        .background(Palette.surface, in: Shapes.panel)
    }

    @ViewBuilder private var ways: some View {
        Way(
            icon: Icons.heart,
            title: "GitHub Sponsors",
            text: "Give monthly or once with your GitHub account.",
            action: "Sponsor on GitHub",
            primary: true
        ) { state.openLink(sponsors) }
        Way(
            icon: Icons.star,
            title: "Ko-fi",
            text: "Give once by card or PayPal. You don't need an account.",
            action: "Open Ko-fi",
            primary: false
        ) { state.openLink(koFi) }
    }
}

private struct Way: View {
    let icon: Icon
    let title: String
    let text: String
    let action: String
    let primary: Bool
    let onClick: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.fieldPadding) {
            Glyph(icon, color: Palette.accent)
            KovaText(title, style: .strong)
            KovaText(text, color: Palette.textSecondary).frame(maxHeight: .infinity, alignment: .top)
            KovaButton(action, kind: primary ? .primary : .plain, onClick: onClick)
        }
        .padding(Sizes.padding)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.field, in: Shapes.panel)
    }
}
