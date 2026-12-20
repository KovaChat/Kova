import SwiftUI

struct TileLayout: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (tile, frame) in zip(subviews, tileFrames(subviews.count, in: bounds.size, gap: Sizes.gap)) {
            tile.place(
                at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY),
                proposal: ProposedViewSize(frame.size)
            )
        }
    }
}

func tileFrames(_ count: Int, in size: CGSize, gap: CGFloat) -> [CGRect] {
    let grid = gridFor(count, width: size.width, height: size.height)
    let height = share(of: size.height, between: grid.rows, gap: gap)
    return (0..<count).map { index in
        let row = index / grid.columns
        let width = share(of: size.width, between: min(grid.columns, count - row * grid.columns), gap: gap)
        return CGRect(
            x: CGFloat(index % grid.columns) * (width + gap), y: CGFloat(row) * (height + gap),
            width: width, height: height
        )
    }
}

private func share(of length: CGFloat, between count: Int, gap: CGFloat) -> CGFloat {
    max((length - gap * CGFloat(count - 1)) / CGFloat(count), 0)
}
