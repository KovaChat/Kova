import SwiftUI

struct Pan: UIGestureRecognizerRepresentable {
    let axis: Axis
    var allowed: () -> Bool = { true }
    let onChanged: (CGFloat) -> Void
    let onEnded: (_ velocity: CGFloat) -> Void

    final class Coordinator: NSObject, UIGestureRecognizerDelegate {
        var pan: Pan

        init(_ pan: Pan) { self.pan = pan }

        func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
            guard let recognizer = recognizer as? UIPanGestureRecognizer, pan.allowed() else {
                return false
            }
            let velocity = recognizer.velocity(in: recognizer.view)
            switch pan.axis {
            case .horizontal:
                return velocity.x > abs(velocity.y) && !scrollsSideways(under: recognizer)
            case .vertical:
                return velocity.y > abs(velocity.x)
            }
        }

        func gestureRecognizer(
            _ recognizer: UIGestureRecognizer,
            shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
        ) -> Bool {
            pan.axis == .vertical && other.view is UIScrollView
        }

        private func scrollsSideways(under recognizer: UIGestureRecognizer) -> Bool {
            let point = recognizer.location(in: recognizer.view)
            var view = recognizer.view?.hitTest(point, with: nil)
            while let current = view, current !== recognizer.view {
                if let scroll = current as? UIScrollView,
                   scroll.contentSize.width > scroll.bounds.width + 1,
                   scroll.contentOffset.x > 0 {
                    return true
                }
                if current is UITextField || current is UISlider {
                    return true
                }
                view = current.superview
            }
            return false
        }
    }

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Coordinator { Coordinator(self) }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let recognizer = UIPanGestureRecognizer()
        recognizer.maximumNumberOfTouches = 1
        recognizer.delegate = context.coordinator
        return recognizer
    }

    func updateUIGestureRecognizer(_ recognizer: UIPanGestureRecognizer, context: Context) {
        context.coordinator.pan = self
    }

    func handleUIGestureRecognizerAction(_ recognizer: UIPanGestureRecognizer, context: Context) {
        let along: (CGPoint) -> CGFloat = { axis == .horizontal ? $0.x : $0.y }
        switch recognizer.state {
        case .changed: onChanged(along(recognizer.translation(in: nil)))
        case .ended: onEnded(along(recognizer.velocity(in: nil)))
        case .cancelled, .failed: onEnded(0)
        default: break
        }
    }
}

enum Slide {
    private static let awayAfter: CGFloat = 0.35
    private static let awayVelocity: CGFloat = 600

    static func leaves(away: CGFloat, velocity: CGFloat) -> Bool {
        velocity > awayVelocity || (away > awayAfter && velocity >= 0)
    }
}
