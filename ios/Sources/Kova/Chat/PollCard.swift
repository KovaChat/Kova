import KovaCore
import SwiftUI

private let pollWidth: CGFloat = 420

func chosenAfter(_ poll: Poll, _ tapped: PollAnswer) -> [String]? {
    let many = poll.maxChoices > 1
    let chosen = poll.answers
        .filter { $0.id == tapped.id ? !$0.mine : many && $0.mine }
        .map(\.id)
    return chosen.count <= max(Int(poll.maxChoices), 1) ? chosen : nil
}

func pollFooter(_ poll: Poll, canVote: Bool) -> String {
    let votes = poll.voters == 1 ? "1 vote" : "\(poll.voters) votes"
    let rest = if poll.ended {
        ". The poll has ended."
    } else if !canVote {
        "."
    } else if poll.answers.contains(where: \.mine) {
        ". Tap your answer again to take it back."
    } else if poll.maxChoices > 1 {
        ". Choose up to \(poll.maxChoices) answers."
    } else if poll.disclosed {
        ". Vote to see the results."
    } else {
        ". Results show when the poll ends."
    }
    return votes + rest
}

struct PollCard: View {
    let poll: Poll
    let id: MessageId
    let own: Bool
    @Environment(\.chatActions) private var actions

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.gap) {
            HStack(alignment: .top, spacing: Sizes.gap) {
                Glyph(Icons.poll)
                KovaText(poll.question, style: .strong)
            }
            ForEach(poll.answers, id: \.id) { answer($0) }
            HStack {
                KovaText(pollFooter(poll, canVote: canVote), style: .small).frame(maxWidth: .infinity, alignment: .leading)
                if own, !poll.ended, actions?.may(\.endPolls) != false { TextLink("End poll") { actions?.endPoll(id) } }
            }
        }
        .padding(Sizes.fieldPadding)
        .frame(maxWidth: pollWidth, alignment: .leading)
        .background(Palette.surface, in: Shapes.small)
        .padding(.top, Sizes.gap / 2)
    }

    private var canVote: Bool { actions?.may(\.vote) != false }

    private func answer(_ answer: PollAnswer) -> some View {
        let results = poll.ended || poll.disclosed && poll.answers.contains(where: \.mine)
        let total = poll.answers.reduce(UInt32(0)) { $0 + $1.votes }
        let most = poll.answers.map(\.votes).max() ?? 0
        let leading = poll.ended && most > 0 && answer.votes == most
        let share = results && total > 0 ? CGFloat(answer.votes) / CGFloat(total) : 0
        let vote = poll.ended || !canVote ? nil : chosenAfter(poll, answer)
        return HStack(spacing: Sizes.fieldPadding) {
            if poll.maxChoices > 1 { CheckMark(checked: answer.mine) } else { RadioMark(selected: answer.mine) }
            KovaText(answer.text, color: answer.mine ? Palette.textBright : Palette.text)
                .frame(maxWidth: .infinity, alignment: .leading)
            if results { KovaText("\(answer.votes)", style: .small) }
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .padding(.vertical, Sizes.gap)
        .frame(minHeight: Sizes.row)
        .background(alignment: .leading) {
            GeometryReader { space in
                (answer.mine || leading ? Palette.selected : Palette.line).frame(width: space.size.width * share)
            }
        }
        .background(Palette.field)
        .clipShape(Shapes.small)
        .messageTap("Vote", enabled: vote != nil) { if let vote { actions?.vote(id, vote) } }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(answer.mine ? .isSelected : [])
    }
}
