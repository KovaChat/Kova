import KovaCore
import SwiftUI

let widestPicture: CGFloat = 400
private let maxHeight: CGFloat = 320
private let minSide: CGFloat = 48
private let stickerSide: CGFloat = 180
private let fallbackWidth: CGFloat = 280
private let fallbackRatio: CGFloat = 4 / 3
private let smallestText: CGFloat = 160
private let playSize: CGFloat = 56
private let blurSize: UInt32 = 32

func fit(
    _ width: UInt32?,
    _ height: UInt32?,
    maxWidth: CGFloat,
    maxHeight: CGFloat = maxHeight
) -> (width: CGFloat, ratio: CGFloat) {
    guard let width, let height, width > 0, height > 0 else {
        return (min(fallbackWidth, maxWidth), fallbackRatio)
    }
    let ratio = min(max(CGFloat(width) / CGFloat(height), minSide / maxHeight), maxWidth / minSide)
    let byHeight = maxHeight * ratio
    let natural = min(CGFloat(width), maxWidth)
    return (max(min(maxWidth, byHeight, natural), min(minSide, byHeight)), ratio)
}

struct Fitted<Content: View>: View {
    let width: UInt32?
    let height: UInt32?
    var limit = maxHeight
    @ViewBuilder let content: (CGFloat, CGFloat) -> Content
    @State private var room: CGFloat = widestPicture

    var body: some View {
        let shown = fit(width, height, maxWidth: min(room, widestPicture), maxHeight: limit)
        content(shown.width, shown.ratio)
            .measuringRoom($room)
            .padding(.top, Sizes.gap / 2)
    }
}

struct PictureAttachment: View {
    let image: CoreImage
    let row: TextRow
    @Environment(\.chatActions) private var actions
    @State private var spot = PictureSpot()

    var body: some View {
        Fitted(width: image.width, height: image.height, limit: image.sticker ? stickerSide : maxHeight) { width, ratio in
            RemotePicture(
                media: image.media,
                thumbnail: !image.animated,
                width: width,
                ratio: ratio,
                label: image.sticker ? "Sticker, \(image.name)" : "Image, \(image.name)",
                blurhash: image.blurhash,
                spot: spot
            ) {
                if !image.sticker { actions?.view([AlbumTile(id: row.key, slide: .picture(image), row: row)], spot) }
            }
        }
    }
}

struct RemotePicture: View {
    let media: MediaRef
    let thumbnail: Bool
    let width: CGFloat
    let ratio: CGFloat
    let label: String
    var blurhash: String?
    var spot: PictureSpot?
    var tile = false
    let onClick: () -> Void
    @Environment(\.pictures) private var pictures
    @Environment(\.messageMenu) private var menu
    @Environment(\.displayScale) private var scale
    @Environment(\.preferences) private var preferences

    var body: some View {
        let pixels = Int(width * scale)
        Group {
            if let pictures {
                Loaded(store: pictures, media: media, variant: thumbnail, width: pixels) { slot in
                    shown(slot)
                        .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
                        .clipped()
                        .contentShape(Rectangle())
                        .messageTap(slot.failed ? "Try again" : "Open") {
                            if slot.failed { pictures.retry(media, thumbnail, width: pixels) } else {
                                spot?.picture = slot.picture
                                onClick()
                            }
                        }
                }
            }
        }
        .frame(width: tile ? nil : width, height: tile ? nil : width / ratio)
        .clipShape(tile ? AnyShape(Rectangle()) : AnyShape(Shapes.small))
        .opacity(spot?.lent == media.key ? 0 : 1)
        .background { if let spot { SpotMark(spot: spot, key: media.key) } }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(label)
        .accessibilityAddTraits(tile ? [.isImage, .isButton] : .isImage)
        .accessibilityActions { if tile, let menu { Button(menuLabel, action: menu) } }
    }

    @ViewBuilder private func shown(_ slot: PictureSlot) -> some View {
        switch slot.state {
        case .ready(let picture):
            PictureView(picture: picture, animated: preferences?.now.animateGifs != false)
                .background(Palette.background)
        case .loading:
            ZStack { Palette.field; if let blurhash { Blur(hash: blurhash) } }
        case .failed:
            ZStack {
                Palette.field
                if width < smallestText {
                    Glyph(Icons.alertCircle, color: Palette.muted)
                } else {
                    KovaText("Couldn't load this image. Tap to try again.", style: .label)
                        .padding(Sizes.gap)
                }
            }
        }
    }
}

private struct Blur: View {
    let hash: String
    @State private var image: UIImage?

    var body: some View {
        Group {
            if let image { Image(uiImage: image).resizable() }
        }
        .task(id: hash) { image = blurImage(hash) }
    }
}

private func blurImage(_ hash: String) -> UIImage? {
    guard let pixels = decodeBlurhash(hash: hash, width: blurSize, height: blurSize),
          let provider = CGDataProvider(data: pixels as CFData),
          let image = CGImage(
              width: Int(blurSize), height: Int(blurSize), bitsPerComponent: 8, bitsPerPixel: 32,
              bytesPerRow: Int(blurSize) * 4, space: CGColorSpaceCreateDeviceRGB(),
              bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
              provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
          )
    else { return nil }
    return UIImage(cgImage: image)
}

struct VideoAttachment: View {
    let video: Video
    let row: TextRow
    @Environment(\.chatActions) private var actions

    var body: some View {
        Fitted(width: video.width, height: video.height) { width, ratio in
            VideoPoster(video: video, width: width, ratio: ratio, label: "Video, \(video.name)") {
                actions?.view([AlbumTile(id: row.key, slide: .video(video), row: row)])
            }
            .overlay(alignment: .bottomTrailing) {
                if let duration = video.durationMs {
                    Line(durationLabel(duration), style: .small, color: Palette.text)
                        .padding(.horizontal, Sizes.gap / 2)
                        .background(Palette.background, in: Shapes.small)
                        .padding(Sizes.gap)
                        .allowsHitTesting(false)
                }
            }
        }
    }
}

struct VideoPoster: View {
    let video: Video
    let width: CGFloat
    let ratio: CGFloat
    let label: String
    var tile = false
    let onClick: () -> Void

    var body: some View {
        ZStack {
            if let poster = video.poster {
                RemotePicture(
                    media: poster, thumbnail: true, width: width, ratio: ratio,
                    label: label, tile: tile, onClick: onClick
                )
            } else {
                Palette.surface
                    .frame(width: tile ? nil : width, height: tile ? nil : width / ratio)
                    .clipShape(tile ? AnyShape(Rectangle()) : AnyShape(Shapes.small))
                    .messageTap("Play", onTap: onClick)
                    .accessibilityLabel(label)
            }
            Glyph(Icons.play, color: Palette.textBright)
                .frame(width: playSize, height: playSize)
                .background(Palette.scrim, in: Shapes.panel)
                .allowsHitTesting(false)
        }
    }
}
