import KovaCore
import SwiftUI
import UIKit

private let displaySide: CGFloat = 2048
private let maxZoom: CGFloat = 5
private let bannerRatio: CGFloat = 3

struct CropPlace {
    let scale: CGFloat
    let origin: CGPoint
    let crop: Crop
}

func placeCrop(frame: CGSize, picture: CGSize, zoom: CGFloat, center: CGPoint) -> CropPlace {
    let scale = max(frame.width / picture.width, frame.height / picture.height) * zoom
    let seen = CGSize(width: frame.width / scale, height: frame.height / scale)
    func start(_ center: CGFloat, _ seen: CGFloat, _ total: CGFloat) -> CGFloat {
        min(max(center * total - seen / 2, 0), max(total - seen, 0))
    }
    let origin = CGPoint(
        x: start(center.x, seen.width, picture.width),
        y: start(center.y, seen.height, picture.height)
    )
    return CropPlace(
        scale: scale,
        origin: origin,
        crop: Crop(
            x: Float(origin.x / picture.width),
            y: Float(origin.y / picture.height),
            width: Float(seen.width / picture.width),
            height: Float(seen.height / picture.height)
        )
    )
}

struct Cropper: View {
    let slot: KovaCore.PictureSlot
    let path: String
    let onDone: (Crop?) -> Void
    let onFailed: () -> Void
    @State private var picture: UIImage?
    @State private var zoom: CGFloat = 1
    @State private var center = CGPoint(x: 0.5, y: 0.5)
    @State private var startZoom: CGFloat?
    @State private var startCenter: CGPoint?

    private var ratio: CGFloat { slot == .avatar ? 1 : bannerRatio }

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.padding) {
            KovaText(slot == .avatar ? "Crop your picture" : "Crop your banner", style: .title)
            KovaText("Drag to move it, pinch to zoom.", style: .label, color: Palette.muted)
            Spacer(minLength: 0)
            Palette.field
                .aspectRatio(ratio, contentMode: .fit)
                .overlay { GeometryReader { geometry in shown(in: geometry.size) } }
                .clipShape(Shapes.panel)
            Spacer(minLength: 0)
            HStack(spacing: Sizes.gap) {
                Spacer()
                KovaButton("Cancel", kind: .quiet) { onDone(nil) }
                KovaButton("Save", kind: .primary, enabled: picture != nil) {
                    guard let picture else { return }
                    let frame = CGSize(width: ratio, height: 1)
                    onDone(placeCrop(frame: frame, picture: picture.size, zoom: zoom, center: center).crop)
                }
            }
        }
        .padding(Sizes.padding)
        .background(Palette.background)
        .task(id: path) {
            let loaded = await Task.detached { decode(path) }.value
            if let loaded { picture = loaded } else { onFailed() }
        }
    }

    @ViewBuilder
    private func shown(in frame: CGSize) -> some View {
        if let picture {
            let place = placeCrop(frame: frame, picture: picture.size, zoom: zoom, center: center)
            Image(uiImage: picture)
                .resizable()
                .frame(width: picture.size.width * place.scale, height: picture.size.height * place.scale)
                .offset(x: -place.origin.x * place.scale, y: -place.origin.y * place.scale)
                .frame(width: frame.width, height: frame.height, alignment: .topLeading)
                .contentShape(Rectangle())
                .gesture(
                    DragGesture()
                        .onChanged { drag in
                            let from = startCenter ?? center
                            startCenter = from
                            let moved = CGPoint(
                                x: from.x - drag.translation.width / place.scale / picture.size.width,
                                y: from.y - drag.translation.height / place.scale / picture.size.height
                            )
                            center = settled(moved, frame: frame, picture: picture.size)
                        }
                        .onEnded { _ in startCenter = nil }
                        .simultaneously(
                            with: MagnifyGesture()
                                .onChanged { pinch in
                                    let from = startZoom ?? zoom
                                    startZoom = from
                                    zoom = min(max(from * pinch.magnification, 1), maxZoom)
                                    center = settled(center, frame: frame, picture: picture.size)
                                }
                                .onEnded { _ in startZoom = nil }
                        )
                )
        }
    }

    private func settled(_ center: CGPoint, frame: CGSize, picture: CGSize) -> CGPoint {
        let crop = placeCrop(frame: frame, picture: picture, zoom: zoom, center: center).crop
        return CGPoint(x: CGFloat(crop.x + crop.width / 2), y: CGFloat(crop.y + crop.height / 2))
    }
}

private func decode(_ path: String) -> UIImage? {
    guard let image = UIImage(contentsOfFile: path) else { return nil }
    let longest = max(image.size.width, image.size.height)
    guard longest > displaySide else { return image }
    let scale = displaySide / longest
    let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
    return UIGraphicsImageRenderer(size: size).image { _ in image.draw(in: CGRect(origin: .zero, size: size)) }
}
