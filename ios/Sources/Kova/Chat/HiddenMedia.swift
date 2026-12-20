import KovaCore
import SwiftUI

private let smallest = CGSize(width: 180, height: 110)

struct MediaWords: Equatable {
    let kind: String
    let name: String

    var show: String { "Show \(name)" }
    var hide: String { "Hide \(name)" }

    init(_ body: MessageBody) {
        (kind, name) = switch body {
        case .image(let image): image.sticker ? ("Sticker", "sticker") : ("Picture", "picture")
        case .video: ("Video", "video")
        default: ("Pictures", "pictures")
        }
    }
}

struct HiddenMedia: View {
    let message: Message
    @Environment(\.chatActions) private var actions

    var body: some View {
        switch message.body {
        case .image(let image): placeholder(Icons.image, image.name, image.size, image.width, image.height)
        case .video(let video): placeholder(Icons.video, video.name, video.size, video.width, video.height)
        default: EmptyView()
        }
    }

    private func placeholder(
        _ icon: Icon, _ name: String, _ size: UInt64?, _ width: UInt32?, _ height: UInt32?
    ) -> some View {
        let words = MediaWords(message.body)
        return Fitted(width: width, height: height) { width, ratio in
            VStack(spacing: Sizes.gap) {
                HStack(spacing: Sizes.gap) {
                    Glyph(icon, color: Palette.muted)
                    Line(words.kind, color: Palette.muted)
                }
                Line([name, sizeLabel(size)].filter { !$0.isEmpty }.joined(separator: ", "), style: .small)
                KovaButton(words.show) { actions?.showMedia(message.id) }
            }
            .padding(Sizes.gap)
            .frame(width: max(width, smallest.width))
            .frame(minHeight: max(width / ratio, smallest.height))
            .background(Palette.field, in: Shapes.small)
        }
    }
}
