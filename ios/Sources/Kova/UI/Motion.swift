import SwiftUI

@MainActor
enum Motion {
    enum Time {
        static let open = 0.22
        static let close = 0.18
        static let send = 0.16
        static let bar = 0.13
        static let jump = 0.2
        static let mark = 0.8
        static let markFade = 0.6
        static let tiles = 0.2
        static let swipeBack = 0.18
        static let arrow = 0.12
    }

    static let curve = UnitCurve.bezier(
        startControlPoint: UnitPoint(x: 0.2, y: 0.9), endControlPoint: UnitPoint(x: 0.25, y: 1)
    )
    static let timing = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.25, 1)
    static var wanted = true

    static var on: Bool { wanted && !UIAccessibility.isReduceMotionEnabled }
    static var slide: Animation? { fade(0.22) }
    static var zoom: Animation? { fade(0.2) }
    static var toggle: Animation? { fade(0.15) }
    static var prompt: Animation? { fade(0.12) }
    static var pulse: Animation? { on ? .easeInOut(duration: 0.9).repeatForever(autoreverses: true) : nil }
    static var spin: Animation? { on ? .linear(duration: 0.9).repeatForever(autoreverses: false) : nil }

    static func move(_ time: TimeInterval) -> Animation? { on ? .timingCurve(curve, duration: time) : nil }

    static func fade(_ time: TimeInterval) -> Animation? { on ? .easeOut(duration: time) : nil }

    static func animate(_ time: TimeInterval, _ change: @escaping () -> Void, then: @escaping () -> Void = {}) {
        guard on else {
            change()
            then()
            return
        }
        let animator = UIViewPropertyAnimator(
            duration: time, controlPoint1: CGPoint(x: 0.2, y: 0.9), controlPoint2: CGPoint(x: 0.25, y: 1),
            animations: change
        )
        animator.addCompletion { _ in then() }
        animator.startAnimation()
    }
}
