import KovaCore
import SwiftUI

private let jumpDistance: CGFloat = 70
private let smoothest = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)

@MainActor @Observable
final class TimelineScroll {
    var firstVisible = 0
    var lastVisible = 0
    var dragging = false
    @ObservationIgnored let glide = Glide()

    var atNewest: Bool {
        guard let table = glide.table, !table.isDragging, !table.isDecelerating else { return false }
        return table.contentOffset.y - glide.lead <= Sizes.row
    }

    func toNewest(moving: Bool = false) {
        guard let table = glide.table, table.numberOfRows(inSection: 0) > 0 else { return }
        jump(to: 0, .top, from: moving ? table.contentOffset.y : nil)
    }

    func jump(to row: Int, _ position: UITableView.ScrollPosition, from: CGFloat?) {
        guard let table = glide.table else { return }
        let path = IndexPath(row: row, section: 0)
        glide.stop()
        table.scrollToRow(at: path, at: position, animated: false)
        guard let from, Motion.on else { return }
        table.layoutIfNeeded()
        let lead = jumpLead(from: from, to: table.contentOffset.y, within: table.offsets)
        table.contentOffset.y += lead
        table.layoutIfNeeded()
        table.scrollToRow(at: path, at: position, animated: false)
        glide.start(lead, over: Motion.Time.jump)
    }
}

@MainActor
final class Glide: NSObject {
    weak var table: UITableView?
    private(set) var lead: CGFloat = 0
    private var link: CADisplayLink?
    private var from: CGFloat = 0
    private var started: CFTimeInterval = 0
    private var time: TimeInterval = 0

    func start(_ distance: CGFloat, over time: TimeInterval) {
        guard Motion.on, table != nil, distance != 0 else { return }
        shift(distance)
        from = lead
        started = CACurrentMediaTime()
        self.time = time
        guard link == nil else { return }
        let link = CADisplayLink(target: self, selector: #selector(step))
        link.preferredFrameRateRange = smoothest
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    func atRest(_ change: () -> Void) {
        let held = lead
        shift(-held)
        change()
        shift(held)
    }

    func stop() {
        link?.invalidate()
        link = nil
        lead = 0
    }

    @objc private func step(_ link: CADisplayLink) {
        let passed = max((link.targetTimestamp - started) / time, 0)
        if table != nil, passed < 1 {
            shift(from * (1 - Motion.curve.value(at: passed)) - lead)
        } else {
            shift(-lead)
            stop()
        }
    }

    private func shift(_ distance: CGFloat) {
        guard let table, distance != 0 else { return }
        let before = table.contentOffset.y
        table.contentOffset.y = max(before + distance, table.offsets.lowerBound)
        lead += table.contentOffset.y - before
    }
}

extension UITableView {
    var offsets: ClosedRange<CGFloat> {
        let lowest = -adjustedContentInset.top
        return lowest...max(lowest, contentSize.height + adjustedContentInset.bottom - bounds.height)
    }
}

func jumpLead(from: CGFloat, to: CGFloat, within offsets: ClosedRange<CGFloat>) -> CGFloat {
    let start = min(max(from, offsets.lowerBound), offsets.upperBound)
    return min(max(start - to, -jumpDistance), jumpDistance)
}

func rowsSent(_ newestFirst: [ChatRow], after previous: String?) -> Int? {
    guard let previous, let index = newestFirst.firstIndex(where: { $0.key == previous }) else { return nil }
    let sent = newestFirst[..<index].contains {
        guard let message = $0.text?.message else { return false }
        return message.own && message.state == .sending
    }
    return sent ? index : nil
}
