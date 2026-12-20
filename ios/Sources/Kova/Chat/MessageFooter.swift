import KovaCore
import SwiftUI

private let chipHeight: CGFloat = 32
private let chipEmoji: CGFloat = 18
private let chipLabel: CGFloat = 140
private let threadWidth: CGFloat = 420

struct Footer: View {
    let message: Message
    let open: Bool
    @Environment(\.chatActions) private var actions

    var body: some View {
        if message.state == .sent {
            if message.edited {
                KovaText(open ? "Hide edits" : "Edited", style: .small)
                    .underline()
                    .padding(.vertical, lineGap * 2)
                    .messageTap(open ? "Hide the earlier versions" : "Show the earlier versions") {
                        actions?.toggleEdits(message.id)
                    }
            }
        } else if let note = message.failure ?? message.uploadPercent.map({ "Uploading \($0)%" }) {
            let failed = message.state == .failed
            FlowLayout(spacing: Sizes.padding) {
                KovaText(note, style: .label, color: failed ? Palette.error : Palette.muted)
                    .frame(maxWidth: failed ? .infinity : nil, alignment: .leading)
                if failed, actions?.may(\.sendMessages) != false { TextLink("Try again") { actions?.retry(message.id) } }
                TextLink(failed ? "Delete" : "Cancel") { actions?.cancel(message.id) }
            }
        }
    }
}

struct Reactions: View {
    let message: Message

    var body: some View {
        FlowLayout(spacing: Sizes.gap / 2) {
            ForEach(message.reactions, id: \.key) { ReactionChip(reaction: $0, message: message) }
        }
        .padding(.top, Sizes.gap / 2)
    }
}

private struct ReactionChip: View {
    let reaction: Reaction
    let message: Message
    @Environment(\.chatActions) private var actions

    var body: some View {
        let color = reaction.mine ? Palette.textBright : Palette.textSecondary
        HStack(spacing: Sizes.gap / 2) {
            if reaction.media?.hidden == true {
                Glyph(Icons.image, size: chipEmoji, color: color, label: "Picture")
            } else if let media = reaction.media {
                Emoticon(media: media, alt: reaction.key, size: chipEmoji)
            } else {
                Line(reaction.key, style: .label, color: color)
                    .frame(maxWidth: chipLabel)
                    .fixedSize(horizontal: true, vertical: false)
            }
            Line("\(reaction.count)", style: .label, color: color)
        }
        .padding(.horizontal, Sizes.gap)
        .frame(minHeight: chipHeight)
        .background(reaction.mine ? Palette.accentField : Palette.field, in: Shapes.small)
        .pressable(onLongPress: { actions?.showReactions(message) }) {
            if changeable { actions?.react(message.id, reaction) } else { actions?.showReactions(message) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityValue(reaction.mine ? "You reacted" : "")
        .accessibilityAction(named: "Who reacted") { actions?.showReactions(message) }
    }

    private var changeable: Bool { actions?.may(reaction.mine ? \.redactOwn : \.react) != false }
}

struct ThreadLine: View {
    let thread: ThreadSummary
    let message: Message
    let clock: Clock
    @Environment(\.chatActions) private var actions

    var body: some View {
        HStack(spacing: Sizes.gap) {
            Glyph(Icons.thread, size: Sizes.avatarSmall)
            Line(repliesLabel(thread.replies), style: .label.with(face: .semibold, color: Palette.text))
            if let latest = thread.latest {
                Avatar(latest.senderId, latest.senderAvatar, size: Sizes.avatarSmall)
                Line(latest.text, style: .label).frame(maxWidth: .infinity, alignment: .leading)
                Line(clock.time(latest.timestampMs), style: .small)
            }
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .frame(maxWidth: threadWidth, minHeight: Sizes.row, alignment: .leading)
        .background(Palette.field, in: Shapes.small)
        .messageTap("Open the thread") { actions?.openThread(message.id.value) }
        .padding(.top, Sizes.gap / 2)
    }
}

func repliesLabel(_ replies: UInt32) -> String { replies == 1 ? "1 reply" : "\(replies) replies" }

struct FlowLayout: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(proposal.width ?? .infinity, subviews)
        let width = rows.map(\.width).max() ?? 0
        let height = rows.map(\.height).reduce(0, +) + spacing * CGFloat(max(rows.count - 1, 0))
        return CGSize(width: proposal.width.map { min($0, width) } ?? width, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for row in arrange(bounds.width, subviews) {
            var x = bounds.minX
            for index in row.items {
                let size = subviews[index].sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
                subviews[index].place(
                    at: CGPoint(x: x, y: y + (row.height - size.height) / 2),
                    proposal: ProposedViewSize(width: min(size.width, bounds.width), height: size.height)
                )
                x += size.width + spacing
            }
            y += row.height + spacing
        }
    }

    private struct FlowRow {
        var items: [Int] = []
        var width: CGFloat = 0
        var height: CGFloat = 0
    }

    private func arrange(_ maxWidth: CGFloat, _ subviews: Subviews) -> [FlowRow] {
        var rows: [FlowRow] = []
        var current = FlowRow()
        for index in subviews.indices {
            let size = subviews[index].sizeThatFits(ProposedViewSize(width: maxWidth, height: nil))
            let wanted = min(size.width, maxWidth)
            if !current.items.isEmpty, current.width + spacing + wanted > maxWidth {
                rows.append(current)
                current = FlowRow()
            }
            current.width += (current.items.isEmpty ? 0 : spacing) + wanted
            current.height = max(current.height, size.height)
            current.items.append(index)
        }
        if !current.items.isEmpty { rows.append(current) }
        return rows
    }
}
