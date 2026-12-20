import SwiftUI
import UIKit

@MainActor @Observable
final class PictureSpot {
    var lent: String?
    @ObservationIgnored var picture: LoadedPicture?
    @ObservationIgnored fileprivate weak var view: UIView?
    @ObservationIgnored fileprivate var key: String?

    func frame(of key: String) -> CGRect? {
        guard self.key == key, let view, view.window != nil else { return nil }
        let frame = view.convert(view.bounds, to: nil)
        var above = view.superview
        while let current = above {
            if current.isHidden { return nil }
            if current is UIScrollView, !current.convert(current.bounds, to: nil).intersects(frame) { return nil }
            above = current.superview
        }
        return frame
    }
}

struct SpotMark: UIViewRepresentable {
    let spot: PictureSpot
    let key: String

    func makeUIView(context: Context) -> UIView {
        let view = UIView()
        view.isUserInteractionEnabled = false
        return view
    }

    func updateUIView(_ view: UIView, context: Context) {
        spot.view = view
        spot.key = key
    }
}
