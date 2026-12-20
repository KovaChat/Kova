import SwiftUI

enum Sizes {
    static let line: CGFloat = 1
    static let gap: CGFloat = 8
    static let padding: CGFloat = 16
    static let row: CGFloat = 48
    static let fieldPadding: CGFloat = 12
    static let header: CGFloat = 56
    static let rail: CGFloat = 64
    static let avatarTimeline: CGFloat = 36
    static let avatarList: CGFloat = 28
    static let avatarSmall: CGFloat = 20
    static let avatarRail: CGFloat = 44
    static let avatarCard: CGFloat = 72
    static let icon: CGFloat = 22
    static let pageWidth: CGFloat = 600
    static let sidePane: CGFloat = 360
}

enum Shapes {
    private static let panelRadius: CGFloat = 14
    private static let sheetRadius: CGFloat = 20
    private static let avatarShare: CGFloat = 0.25

    static let small = RoundedRectangle(cornerRadius: 8)
    static let panel = RoundedRectangle(cornerRadius: panelRadius)
    static let sheet = UnevenRoundedRectangle(topLeadingRadius: sheetRadius, topTrailingRadius: sheetRadius)
    static let bubble = UnevenRoundedRectangle(
        topLeadingRadius: panelRadius,
        bottomLeadingRadius: 4,
        bottomTrailingRadius: panelRadius,
        topTrailingRadius: panelRadius
    )

    static func avatar(_ size: CGFloat) -> RoundedRectangle {
        RoundedRectangle(cornerRadius: min(size * avatarShare, panelRadius))
    }
}
