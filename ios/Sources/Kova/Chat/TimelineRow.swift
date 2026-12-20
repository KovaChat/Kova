import KovaCore
import SwiftUI

struct TimelineRow: View {
    let row: ChatRow
    let index: Int
    let newestFirst: [ChatRow]
    let shown: TimelineTable

    var body: some View {
        let blocks = shown.state.blocks
        if let reason = hiddenReason(row, blocks) {
            let older = index + 1 < newestFirst.count ? newestFirst[index + 1] : nil
            if older.flatMap({ hiddenReason($0, blocks) }) == nil {
                HiddenLine(reason: reason) { blocks.show(hiddenRun(newestFirst, index, blocks)) }
            } else {
                Color.clear.frame(height: Sizes.line)
            }
        } else {
            VStack(alignment: .leading, spacing: 0) {
                switch row {
                case .day(let day): DayLine(label: day.label)
                case .change(let change):
                    ChangeLine(row: change, expanded: change.run.map { shown.expandedRuns.contains($0.head) } ?? false)
                case .text(let text):
                    if text.unreadStart { NewLine() }
                    MessageItem(
                        row: text,
                        opened: shown.opened,
                        highlighted: shown.highlighted,
                        clock: shown.state.clock,
                        showThread: shown.showThread,
                        histories: shown.histories
                    )
                }
            }
        }
    }
}
