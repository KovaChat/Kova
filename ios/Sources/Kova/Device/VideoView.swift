import KovaCore
import SwiftUI
import UIKit

struct VideoView: UIViewRepresentable {
    let feedId: String
    let mirrored: Bool

    func makeUIView(context: Context) -> FeedView {
        let view = FeedView()
        view.show(feedId)
        return view
    }

    func updateUIView(_ view: FeedView, context: Context) {
        view.transform = mirrored ? CGAffineTransform(scaleX: -1, y: 1) : .identity
        view.show(feedId)
    }

    static func dismantleUIView(_ view: FeedView, coordinator: ()) { view.stop() }
}

final class FeedView: UIView {
    private var feed: String?
    private var painting: Task<Void, Never>?
    private let colors = CGColorSpaceCreateDeviceRGB()

    override init(frame: CGRect) {
        super.init(frame: frame)
        layer.contentsGravity = .resizeAspect
        backgroundColor = .clear
    }

    required init?(coder: NSCoder) { nil }

    func show(_ id: String) {
        guard id != feed else { return }
        feed = id
        restart()
    }

    func stop() {
        painting?.cancel()
        painting = nil
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { stop() } else { restart() }
    }

    private func restart() {
        stop()
        guard let feed, window != nil else { return }
        let scale = UIScreen.main.scale
        painting = Task { [weak self] in
            while !Task.isCancelled {
                guard let self else { return }
                let size = self.bounds.size
                guard let picture = await nextPicture(
                    feedId: feed, width: UInt32(size.width * scale), height: UInt32(size.height * scale)
                ) else { return }
                guard !Task.isCancelled, let pixels = KovaCore.picture(feedId: feed) else { continue }
                self.layer.contents = self.image(pixels, Int(picture.width), Int(picture.height))
            }
        }
    }

    private func image(_ pixels: Data, _ width: Int, _ height: Int) -> CGImage? {
        guard width > 0, height > 0, pixels.count >= width * height * 4,
              let provider = CGDataProvider(data: pixels as CFData)
        else { return nil }
        return CGImage(
            width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
            space: colors, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
            provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
        )
    }
}
