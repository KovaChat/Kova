import KovaCore
import SwiftUI
import UIKit

private let loadAhead = 15
private let nearEnd = 3
private let estimatedRow: CGFloat = 64
private let olderKey = "older"
private let startKey = "start"

struct TimelineTable: UIViewRepresentable {
    let state: AppState
    let actions: ChatActions
    let placed: PlacedRows
    let opened: [String: Opened]
    let expandedRuns: Set<String>
    let histories: [String: EditHistory]
    let highlighted: String?
    let reachedStart: Bool
    let showThread: Bool
    let scroll: TimelineScroll
    let cameFrom: UInt64?
    let focused: Bool
    let onArrived: () -> Void
    let onNearStart: () -> Void
    let onNearEnd: () -> Void
    let onReading: (MessageId?) -> Void

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> UITableView {
        let table = UITableView(frame: .zero, style: .plain)
        table.transform = CGAffineTransform(scaleX: 1, y: -1)
        table.separatorStyle = .none
        table.backgroundColor = .clear
        table.allowsSelection = false
        table.keyboardDismissMode = .interactive
        table.estimatedRowHeight = estimatedRow
        table.rowHeight = UITableView.automaticDimension
        table.selfSizingInvalidation = .enabledIncludingConstraints
        table.contentInset = UIEdgeInsets(top: Sizes.gap, left: 0, bottom: Sizes.gap, right: 0)
        table.register(UITableViewCell.self, forCellReuseIdentifier: "row")
        table.delegate = context.coordinator
        context.coordinator.attach(table)
        scroll.glide.table = table
        return table
    }

    func updateUIView(_ table: UITableView, context: Context) {
        context.coordinator.update(self)
    }

    final class Coordinator: NSObject, UITableViewDelegate {
        private var shown: TimelineTable?
        private var source: UITableViewDiffableDataSource<Int, String>?
        private var byKey: [String: ChatRow] = [:]
        private var newestFirst: [ChatRow] = []
        private var keys: [String] = []
        private lazy var swipe = SwipeReply(
            allowed: { [weak self] in self?.replyable(at: $0) },
            reply: { [weak self] in self?.shown?.actions.reply($0) }
        )

        func attach(_ table: UITableView) {
            source = UITableViewDiffableDataSource(tableView: table) { [weak self] table, path, key in
                let cell = table.dequeueReusableCell(withIdentifier: "row", for: path)
                cell.backgroundColor = .clear
                if let self, let shown = self.shown {
                    MainActor.assumeIsolated {
                        cell.contentConfiguration = UIHostingConfiguration {
                            self.content(key, path.row, shown)
                        }
                        .margins(.all, 0)
                        .minSize(height: 0)
                    }
                }
                return cell
            }
            source?.defaultRowAnimation = .none
            swipe.attach(table)
        }

        @MainActor
        func update(_ next: TimelineTable) {
            let before = shown
            shown = next
            let fresh = Array(next.placed.rows.reversed())
            var changed: [String] = []
            var nextByKey: [String: ChatRow] = [:]
            for row in fresh {
                nextByKey[row.key] = row
                if let old = byKey[row.key], old != row { changed.append(row.key) }
            }
            let last = next.reachedStart ? (next.placed.first.isEmpty ? [] : [startKey]) : [olderKey]
            let nextKeys = fresh.map(\.key) + last
            if let before { changed += touched(before, next, fresh) }
            let newestBefore = newestFirst.first?.key
            newestFirst = fresh
            byKey = nextByKey
            guard let source else { return }
            let sameOrder = nextKeys == keys
            keys = nextKeys
            var snapshot = sameOrder ? source.snapshot() : NSDiffableDataSourceSnapshot<Int, String>()
            if !sameOrder {
                snapshot.appendSections([0])
                snapshot.appendItems(nextKeys)
            }
            let present = Set(snapshot.itemIdentifiers)
            let refresh = changed.filter(present.contains)
            if !refresh.isEmpty { snapshot.reconfigureItems(refresh) }
            guard !sameOrder || !refresh.isEmpty, let table = next.scroll.glide.table else { return }
            let from = table.contentOffset.y
            let atNewest = next.scroll.atNewest
            let target = next.highlighted.flatMap(place)
            let jumps = target != nil && before?.highlighted != next.highlighted
            next.scroll.glide.atRest {
                let sameHeights = sameOrder && before?.placed.below == next.placed.below
                let anchor = sameHeights ? nil : self.anchor(table)
                let unfolded = sameOrder ? before.flatMap { self.unfolded($0, next) } : nil
                let top = unfolded.map { table.rectForRow(at: $0).maxY }
                source.apply(snapshot, animatingDifferences: false)
                if let anchor { restore(anchor, table) }
                if let unfolded, let top { growDown(unfolded, from: top, table) }
                if let target, !jumps, !sameOrder {
                    table.scrollToRow(at: IndexPath(row: target, section: 0), at: .middle, animated: false)
                }
            }
            if let target, jumps {
                let older = next.cameFrom.map { fresh[target].timestampMs <= $0 }
                next.scroll.jump(to: target, .middle, from: older.map { $0 ? -.infinity : .infinity } ?? from)
                next.onArrived()
            } else if next.cameFrom != nil, !next.focused, newestBefore == nil, !fresh.isEmpty {
                next.scroll.jump(to: 0, .top, from: .infinity)
                next.onArrived()
            } else if !sameOrder, atNewest, let sent = rowsSent(fresh, after: newestBefore) {
                table.layoutIfNeeded()
                let height = table.rectForRow(at: IndexPath(row: sent, section: 0)).minY
                next.scroll.glide.start(min(height, table.bounds.height), over: Motion.Time.send)
            }
            reportVisible(table)
        }

        private func place(_ key: String) -> Int? {
            newestFirst.firstIndex { $0.holds(key) } ?? keys.firstIndex(of: key)
        }

        @MainActor
        private func replyable(at path: IndexPath) -> TextRow? {
            guard let shown, shown.state.overlay == nil, newestFirst.indices.contains(path.row),
                  let row = newestFirst[path.row].text, shown.actions.canReply(row),
                  hiddenReason(newestFirst[path.row], shown.state.blocks) == nil
            else { return nil }
            return row
        }

        @MainActor @ViewBuilder
        private func content(_ key: String, _ index: Int, _ shown: TimelineTable) -> some View {
            Group {
                if key == olderKey {
                    Spinner().frame(maxWidth: .infinity, minHeight: Sizes.row)
                } else if key == startKey {
                    transfers(shown.placed.first, shown.state)
                } else if let row = byKey[key] {
                    VStack(alignment: .leading, spacing: 0) {
                        TimelineRow(
                            row: row,
                            index: newestFirst.firstIndex { $0.key == key } ?? index,
                            newestFirst: newestFirst,
                            shown: shown
                        )
                        transfers(shown.placed.below[key] ?? [], shown.state)
                    }
                }
            }
            .scaleEffect(x: 1, y: -1)
            .kovaEnvironment(shown.state)
            .environment(\.chatActions, shown.actions)
        }

        private func transfers(_ shown: [PlacedCard], _ state: AppState) -> some View {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(shown, id: \.transfer.id) {
                    TransferRow(state: state, transfer: $0.transfer, joined: $0.joined)
                }
            }
        }

        private func touched(_ before: TimelineTable, _ next: TimelineTable, _ rows: [ChatRow]) -> [String] {
            var keys = Set<String>()
            func touch(_ key: String) { if let row = rows.first(where: { $0.holds(key) }) { keys.insert(row.key) } }
            for key in Set(before.placed.below.keys).union(next.placed.below.keys)
            where before.placed.below[key] != next.placed.below[key] {
                keys.insert(key)
            }
            if before.placed.first != next.placed.first { keys.insert(startKey) }
            for key in Set(before.opened.keys).union(next.opened.keys) where before.opened[key] != next.opened[key] {
                touch(key)
            }
            let runs = before.expandedRuns.symmetricDifference(next.expandedRuns)
            let histories = Set(before.histories.keys).union(next.histories.keys)
                .filter { before.histories[$0] != next.histories[$0] }
            for case .change(let change) in rows where change.run.map({ runs.contains($0.head) }) == true {
                keys.insert(change.key)
            }
            for case .text(let text) in rows
            where text.parts.contains(where: { histories.contains($0.message.id.value) }) {
                keys.insert(text.key)
            }
            if before.highlighted != next.highlighted {
                [before.highlighted, next.highlighted].compactMap(\.self).forEach(touch)
            }
            return Array(keys)
        }

        private func unfolded(_ before: TimelineTable, _ next: TimelineTable) -> IndexPath? {
            next.opened
                .first { key, opened in !opened.blocks.isSubset(of: before.opened[key]?.blocks ?? []) }
                .flatMap { place($0.key) }
                .map { IndexPath(row: $0, section: 0) }
        }

        // The table holds the bottom of a message, but who opens a long code block reads on from its top.
        private func growDown(_ path: IndexPath, from top: CGFloat, _ table: UITableView) {
            table.layoutIfNeeded()
            table.contentOffset.y += table.rectForRow(at: path).maxY - top
        }

        private func anchor(_ table: UITableView) -> (String, CGFloat)? {
            guard table.contentOffset.y > Sizes.row,
                  let path = table.indexPathsForVisibleRows?.first,
                  path.row < keys.count
            else { return nil }
            let frame = table.rectForRow(at: path)
            return (keys[path.row], frame.minY - table.contentOffset.y)
        }

        private func restore(_ anchor: (String, CGFloat), _ table: UITableView) {
            guard let index = place(anchor.0) else { return }
            table.layoutIfNeeded()
            let frame = table.rectForRow(at: IndexPath(row: index, section: 0))
            table.contentOffset.y = frame.minY - anchor.1
        }

        @MainActor
        func scrollViewDidScroll(_ scroll: UIScrollView) {
            guard let table = scroll as? UITableView else { return }
            reportVisible(table)
        }

        @MainActor
        func scrollViewWillBeginDragging(_ scroll: UIScrollView) {
            shown?.scroll.glide.stop()
            shown?.scroll.dragging = true
        }

        @MainActor
        func scrollViewDidEndDragging(_ scroll: UIScrollView, willDecelerate decelerate: Bool) {
            if !decelerate { settled(scroll) }
        }

        @MainActor
        func scrollViewDidEndDecelerating(_ scroll: UIScrollView) { settled(scroll) }

        @MainActor
        private func settled(_ scroll: UIScrollView) {
            guard let shown, let table = scroll as? UITableView else { return }
            shown.scroll.dragging = false
            let first = table.indexPathsForVisibleRows?.map(\.row).min() ?? 0
            shown.onReading(first <= nearEnd ? nil : lastSent(from: first))
        }

        @MainActor
        private func reportVisible(_ table: UITableView) {
            guard let shown else { return }
            let visible = table.indexPathsForVisibleRows?.map(\.row) ?? []
            let first = visible.min() ?? 0
            let last = visible.max() ?? 0
            if shown.scroll.firstVisible != first { shown.scroll.firstVisible = first }
            if shown.scroll.lastVisible != last { shown.scroll.lastVisible = last }
            if !shown.reachedStart, !newestFirst.isEmpty, last >= keys.count - loadAhead { shown.onNearStart() }
            if first < nearEnd { shown.onNearEnd() }
        }

        private func lastSent(from index: Int) -> MessageId? {
            newestFirst.dropFirst(index).lazy
                .compactMap { $0.text?.parts.last { $0.message.id.sent }?.message.id }
                .first
        }
    }
}
