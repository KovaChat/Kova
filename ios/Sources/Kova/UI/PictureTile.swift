import ImageIO
import SwiftUI

private let tileSize: CGFloat = 64

struct PictureTile: View {
    let path: String?
    let label: String
    let toasts: Toasts
    let onPicked: (String) -> Void
    @State private var picking = false
    @State private var picture: UIImage?
    @Environment(\.displayScale) private var scale

    var body: some View {
        ZStack {
            Palette.field
            if let picture {
                Image(uiImage: picture).resizable().scaledToFill()
            } else {
                Glyph(Icons.imagePlus)
            }
        }
        .frame(width: tileSize, height: tileSize)
        .clipShape(Circle())
        .contentShape(Circle())
        .onTapGesture { picking = true }
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { picking = true }
        .picturePicker($picking, toasts: toasts, onPicked: onPicked)
        .task(id: path) { picture = await thumbnail(path, tileSize * scale) }
    }
}

private func thumbnail(_ path: String?, _ size: CGFloat) async -> UIImage? {
    guard let path else { return nil }
    return await Task.detached(priority: .userInitiated) {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: size * 2,
        ]
        guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
              let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        else { return nil }
        return UIImage(cgImage: image)
    }.value
}
