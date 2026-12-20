import ImageIO
import SwiftUI

struct LoadedPicture {
    let still: UIImage
    let animation: Data?

    var cost: Int {
        let pixels = still.size.width * still.scale * still.size.height * still.scale
        return Int(pixels) * 4 + (animation?.count ?? 0)
    }
}

func decode(_ bytes: Data, width: Int) -> LoadedPicture? {
    guard let source = CGImageSourceCreateWithData(bytes as CFData, nil),
          let size = pictureSize(source)
    else { return nil }
    let scale = min(1, CGFloat(width) / max(size.width, 1))
    let longest = max(size.width, size.height) * scale
    guard let still = thumbnail(source, longest: longest) else { return nil }
    let animated = CGImageSourceGetCount(source) > 1
    return LoadedPicture(still: still, animation: animated ? bytes : nil)
}

func decodeSmall(_ bytes: Data, size: Int) -> LoadedPicture? {
    guard let source = CGImageSourceCreateWithData(bytes as CFData, nil),
          let full = pictureSize(source)
    else { return nil }
    let shortest = max(min(full.width, full.height), 1)
    let scale = min(1, CGFloat(size) / shortest)
    return thumbnail(source, longest: max(full.width, full.height) * scale)
        .map { LoadedPicture(still: $0, animation: nil) }
}

func pictureSize(_ source: CGImageSource) -> CGSize? {
    guard let found = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
          let width = found[kCGImagePropertyPixelWidth] as? CGFloat,
          let height = found[kCGImagePropertyPixelHeight] as? CGFloat
    else { return nil }
    let turned = (found[kCGImagePropertyOrientation] as? UInt32).map { $0 > 4 } ?? false
    return turned ? CGSize(width: height, height: width) : CGSize(width: width, height: height)
}

private func thumbnail(_ source: CGImageSource, longest: CGFloat) -> UIImage? {
    let options: [CFString: Any] = [
        kCGImageSourceCreateThumbnailFromImageAlways: true,
        kCGImageSourceCreateThumbnailWithTransform: true,
        kCGImageSourceShouldCacheImmediately: true,
        kCGImageSourceThumbnailMaxPixelSize: max(Int(longest.rounded(.up)), 1),
    ]
    return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        .map { UIImage(cgImage: $0) }
}

struct PictureView: View {
    let picture: LoadedPicture
    var animated = true
    var contentMode = ContentMode.fill

    var body: some View {
        if animated, let animation = picture.animation {
            AnimatedPicture(still: picture.still, data: animation, contentMode: contentMode)
        } else {
            Image(uiImage: picture.still).resizable().aspectRatio(contentMode: contentMode)
        }
    }
}

private struct AnimatedPicture: UIViewRepresentable {
    let still: UIImage
    let data: Data
    let contentMode: ContentMode

    func makeUIView(context: Context) -> PlayingImageView {
        let view = PlayingImageView()
        view.clipsToBounds = true
        view.setContentHuggingPriority(.defaultLow, for: .horizontal)
        view.setContentHuggingPriority(.defaultLow, for: .vertical)
        view.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        view.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        return view
    }

    func updateUIView(_ view: PlayingImageView, context: Context) {
        view.contentMode = contentMode == .fill ? .scaleAspectFill : .scaleAspectFit
        view.show(still, data)
    }

    func sizeThatFits(
        _ proposal: ProposedViewSize,
        uiView: PlayingImageView,
        context: Context
    ) -> CGSize? {
        proposal.replacingUnspecifiedDimensions(by: still.size)
    }
}

private final class PlayingImageView: UIImageView {
    private var data: Data?
    private var run = 0

    func show(_ still: UIImage, _ data: Data) {
        guard data != self.data else { return }
        self.data = data
        image = still
        restart()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        restart()
    }

    private func restart() {
        run += 1
        guard let data, window != nil else { return }
        let current = run
        CGAnimateImageDataWithBlock(data as CFData, nil) { [weak self] _, frame, stop in
            guard let self, self.run == current else {
                stop.pointee = true
                return
            }
            self.image = UIImage(cgImage: frame)
        }
    }
}
