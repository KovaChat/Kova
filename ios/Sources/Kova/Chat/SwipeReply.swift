import KovaCore
import SwiftUI
import UIKit

private let replyAt: CGFloat = 56
private let resistance: CGFloat = 0.25
private let steepest: CGFloat = 0.6
private let unlitScale: CGFloat = 0.85
private let backKey = "back"

func startsReply(_ velocity: CGPoint) -> Bool {
    velocity.x < 0 && abs(velocity.y) < -velocity.x * steepest
}

func swipeDistance(_ translation: CGFloat) -> CGFloat {
    let pulled = max(-translation, 0)
    return pulled <= replyAt ? pulled : replyAt + (pulled - replyAt) * resistance
}

func swipeReplies(_ distance: CGFloat) -> Bool { distance >= replyAt }

@MainActor
final class SwipeReply: NSObject, UIGestureRecognizerDelegate {
    private struct Held {
        let cell: UITableViewCell
        let row: TextRow
        let arrow: ReplyArrow
    }

    private let allowed: (IndexPath) -> TextRow?
    private let reply: (TextRow) -> Void
    private let haptic = UIImpactFeedbackGenerator(style: .light)
    private var held: Held?

    init(allowed: @escaping (IndexPath) -> TextRow?, reply: @escaping (TextRow) -> Void) {
        self.allowed = allowed
        self.reply = reply
    }

    func attach(_ table: UITableView) {
        let pan = UIPanGestureRecognizer(target: self, action: #selector(dragged))
        pan.delegate = self
        table.addGestureRecognizer(pan)
    }

    func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
        guard let pan = recognizer as? UIPanGestureRecognizer, let table = pan.view as? UITableView,
              !table.isDragging, startsReply(pan.velocity(in: nil)), let (_, cell) = row(under: pan, table)
        else { return false }
        return !cell.keepsSideways(pan.location(in: cell))
    }

    @objc private func dragged(_ pan: UIPanGestureRecognizer) {
        guard let table = pan.view as? UITableView else { return }
        switch pan.state {
        case .began:
            guard let (row, cell) = row(under: pan, table) else { return }
            pan.setTranslation(.zero, in: nil)
            cell.contentView.layer.removeAnimation(forKey: backKey)
            held = Held(cell: cell, row: row, arrow: ReplyArrow(in: cell))
            haptic.prepare()
        case .changed:
            guard let held else { return }
            guard let path = table.indexPath(for: held.cell), allowed(path)?.holds(held.row.key) == true else {
                release(held)
                return
            }
            pull(held, to: swipeDistance(pan.translation(in: nil).x))
        case .ended:
            guard let held else { return }
            if held.arrow.lit { reply(held.row) }
            release(held)
        default:
            if let held { release(held) }
        }
    }

    private func row(under pan: UIPanGestureRecognizer, _ table: UITableView) -> (TextRow, UITableViewCell)? {
        guard let path = table.indexPathForRow(at: pan.location(in: table)), let row = allowed(path),
              let cell = table.cellForRow(at: path)
        else { return nil }
        let part = cell.replyKey(pan.location(in: cell))
        return (row.album.first { $0.key == part } ?? row, cell)
    }

    private func pull(_ held: Held, to distance: CGFloat) {
        held.cell.contentView.layer.sublayerTransform = CATransform3DMakeTranslation(-distance, 0, 0)
        held.arrow.reveal(distance)
        let lit = swipeReplies(distance)
        guard lit != held.arrow.lit else { return }
        held.arrow.light(lit)
        if lit { haptic.impactOccurred() } else { haptic.prepare() }
    }

    private func release(_ held: Held) {
        self.held = nil
        let layer = held.cell.contentView.layer
        if Motion.on {
            let back = CABasicAnimation(keyPath: "sublayerTransform")
            back.fromValue = layer.sublayerTransform
            back.duration = Motion.Time.swipeBack
            back.timingFunction = Motion.timing
            layer.add(back, forKey: backKey)
        }
        layer.sublayerTransform = CATransform3DIdentity
        Motion.animate(Motion.Time.swipeBack) {
            held.arrow.reveal(0)
        } then: {
            held.arrow.removeFromSuperview()
        }
    }
}

private final class ReplyArrow: UIView {
    private let glyph = UILabel()
    private(set) var lit = false

    init(in cell: UITableViewCell) {
        super.init(frame: .zero)
        clipsToBounds = true
        isUserInteractionEnabled = false
        accessibilityElementsHidden = true
        glyph.text = Icons.reply.glyph
        glyph.font = UIFont(name: TypeStyle.Face.icons.rawValue, size: Sizes.icon)
        glyph.textColor = UIColor(Palette.muted)
        glyph.sizeToFit()
        glyph.transform = upright(1)
        addSubview(glyph)
        cell.addSubview(self)
        reveal(0)
    }

    required init?(coder: NSCoder) { nil }

    func reveal(_ width: CGFloat) {
        guard let cell = superview else { return }
        frame = CGRect(x: cell.bounds.width - width, y: 0, width: width, height: cell.bounds.height)
        glyph.center = CGPoint(x: width - Sizes.padding - Sizes.icon / 2, y: cell.bounds.height / 2)
    }

    func light(_ lit: Bool) {
        self.lit = lit
        glyph.textColor = UIColor(lit ? Palette.accent : Palette.muted)
        guard lit, Motion.on else { return }
        glyph.transform = upright(unlitScale)
        Motion.animate(Motion.Time.arrow) { self.glyph.transform = self.upright(1) }
    }

    // The table is upside down so that the newest message is its first row.
    private func upright(_ scale: CGFloat) -> CGAffineTransform { CGAffineTransform(scaleX: scale, y: -scale) }
}

struct KeepsSideways: UIViewRepresentable {
    fileprivate final class Mark: UIView {}

    func makeUIView(context: Context) -> UIView {
        let mark = Mark()
        mark.isUserInteractionEnabled = false
        return mark
    }

    func updateUIView(_ view: UIView, context: Context) {}
}

// Names the message of an album that lies under the finger.
struct ReplyMark: UIViewRepresentable {
    fileprivate final class Mark: UIView {
        var key = ""
    }

    let key: String

    func makeUIView(context: Context) -> UIView {
        let mark = Mark()
        mark.isUserInteractionEnabled = false
        return mark
    }

    func updateUIView(_ view: UIView, context: Context) { (view as? Mark)?.key = key }
}

private extension UIView {
    func replyKey(_ point: CGPoint) -> String? {
        if let mark = self as? ReplyMark.Mark { return bounds.contains(point) ? mark.key : nil }
        return subviews.lazy.compactMap { $0.replyKey(self.convert(point, to: $0)) }.first
    }

    func keepsSideways(_ point: CGPoint) -> Bool {
        if bounds.contains(point) {
            if self is KeepsSideways.Mark { return true }
            if let scroll = self as? UIScrollView, scroll.contentSize.width > scroll.bounds.width + 1 { return true }
        }
        return subviews.contains { $0.keepsSideways(convert(point, to: $0)) }
    }
}
