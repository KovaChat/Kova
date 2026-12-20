import SwiftUI

private let labelWidth: CGFloat = 140
private let at1405: UInt64 = (14 * 3600 + 5 * 60) * 1000
private let at1407: UInt64 = (14 * 3600 + 7 * 60) * 1000

private struct Sample {
    let userId: String
    let name: String
    let timeMs: UInt64
    let text: String
}

private let samples = [
    Sample(userId: "@maya:example.org", name: "Maya", timeMs: at1405, text: "Did you see the photos from the trip?"),
    Sample(userId: "@leo:example.org", name: "Leo", timeMs: at1407, text: "Yes! The one at the lake is my favorite."),
]

struct LookQuestion: View {
    let state: AppState
    let onDone: () -> Void

    var body: some View {
        let now = state.preferences.now
        ScrollView {
            VStack(alignment: .leading, spacing: Sizes.padding) {
                KovaText("How should Kova look?", style: .page).accessibilityAddTraits(.isHeader)
                KovaText("Pick what feels right. The preview changes as you choose, and you can change all of it later in the settings under Appearance.", color: Palette.textSecondary)
                LookPreview(choices: now)
                option("Messages") {
                    pick("Comfortable", !now.compact) { $0.compact = false }
                    pick("Compact", now.compact) { $0.compact = true }
                }
                option("Profile pictures") {
                    pick("Rounded squares", !now.roundAvatars) { $0.roundAvatars = false }
                    pick("Circles", now.roundAvatars) { $0.roundAvatars = true }
                }
                option("Clock") {
                    pick("2:05 PM", !now.clock24h) { $0.clock24h = false }
                    pick("14:05", now.clock24h) { $0.clock24h = true }
                }
                KovaButton("Start using Kova", kind: .primary, wide: true, onClick: onDone)
            }
            .frame(maxWidth: Sizes.pageWidth, alignment: .leading)
            .padding(Sizes.padding)
            .frame(maxWidth: .infinity)
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(Palette.background.ignoresSafeArea())
    }

    private func option(_ label: String, @ViewBuilder choices: () -> some View) -> some View {
        let choices = HStack(spacing: Sizes.gap) { choices() }
        return ViewThatFits(in: .horizontal) {
            HStack(spacing: Sizes.padding) {
                KovaText(label, color: Palette.textSecondary).frame(width: labelWidth, alignment: .leading)
                choices
            }
            VStack(alignment: .leading, spacing: Sizes.gap) {
                KovaText(label, color: Palette.textSecondary)
                choices
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
    }

    private func pick(_ label: String, _ selected: Bool, _ apply: @escaping (inout Choices) -> Void) -> some View {
        Line(label, color: selected ? Palette.textBright : Palette.textSecondary)
            .padding(.horizontal, Sizes.fieldPadding)
            .padding(.vertical, Sizes.gap)
            .background(selected ? Palette.selected : Palette.field, in: Shapes.small)
            .pressable { state.change(apply) }
            .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

private struct LookPreview: View {
    let choices: Choices

    var body: some View {
        let clock = Clock(zone: .gmt, clock24h: choices.clock24h)
        let shape: AvatarShape = choices.roundAvatars ? .circle : .square
        VStack(alignment: .leading, spacing: messageGap(compact: choices.compact)) {
            ForEach(samples, id: \.userId) { sample in
                let color = Palette.sender(sample.userId)
                HStack(alignment: .top, spacing: Sizes.fieldPadding) {
                    if choices.showAvatars {
                        Line(String(sample.name.prefix(1)), style: .strong, color: Palette.onAccent)
                            .frame(width: Sizes.avatarTimeline, height: Sizes.avatarTimeline)
                            .background(color, in: shape.shape(Sizes.avatarTimeline))
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
                            Line(sample.name, style: .strong, color: color)
                            Line(clock.time(sample.timeMs), style: .small)
                        }
                        KovaText(sample.text)
                    }
                }
                .accessibilityElement(children: .combine)
            }
        }
        .padding(Sizes.padding)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.surface, in: Shapes.panel)
    }
}
