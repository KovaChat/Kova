import KovaCore
import SwiftUI

private let presenceSize: CGFloat = 12
private let presenceBorder: CGFloat = 2
private let cornerOffset: CGFloat = 3
private let tagSize: CGFloat = 14
private let tagLetters = 2

enum AvatarShape {
    case square, circle

    func shape(_ size: CGFloat) -> AnyShape {
        switch self {
        case .square: AnyShape(Shapes.avatar(size))
        case .circle: AnyShape(Circle())
        }
    }
}

struct Avatar: View {
    let seed: String
    let media: MediaRef?
    let size: CGFloat
    var shape: AvatarShape?
    var presence: Color?
    var around = Palette.background
    @Environment(\.preferences) private var preferences

    init(
        _ seed: String,
        _ media: MediaRef?,
        size: CGFloat,
        shape: AvatarShape? = nil,
        presence: Color? = nil,
        around: Color = Palette.background
    ) {
        self.seed = seed
        self.media = media
        self.size = size
        self.shape = shape
        self.presence = presence
        self.around = around
    }

    var body: some View {
        let shown = shape ?? (preferences?.now.roundAvatars == true ? .circle : .square)
        let presenceOffset = shown == .circle ? 0 : cornerOffset
        AvatarPicture(media: media, size: size) { Palette.sender(seed) }
            .clipShape(shown.shape(size))
            .overlay(alignment: .bottomTrailing) {
                if let presence {
                    Circle()
                        .fill(presence)
                        .strokeBorder(around, lineWidth: presenceBorder)
                        .frame(width: presenceSize, height: presenceSize)
                        .offset(x: presenceOffset, y: presenceOffset)
                }
            }
            .accessibilityHidden(true)
    }
}

struct SpaceTile: View {
    let name: String
    let media: MediaRef?
    let open: Bool

    var body: some View {
        AvatarPicture(media: media, size: Sizes.avatarRail) {
            (open ? Palette.selected : Palette.field).overlay {
                Text(verbatim: initials(name))
                    .font(.custom(TypeStyle.Face.semibold.rawValue, fixedSize: tagSize))
                    .foregroundStyle(open ? Palette.textBright : Palette.textSecondary)
            }
        }
        .clipShape(open ? AnyShape(Shapes.small) : AnyShape(Circle()))
    }
}

struct AvatarPicture<Fallback: View>: View {
    let media: MediaRef?
    let size: CGFloat
    @ViewBuilder let fallback: () -> Fallback
    @Environment(\.avatars) private var avatars
    @Environment(\.displayScale) private var scale

    var body: some View {
        Group {
            if let media, let avatars {
                let wanted = Avatars.thumbnail(size * scale)
                Loaded(store: avatars, media: media, variant: wanted, width: Int(wanted)) { slot in
                    if let picture = slot.picture {
                        PictureView(picture: picture)
                    } else {
                        fallback()
                    }
                }
            } else {
                fallback()
            }
        }
        .frame(width: size, height: size)
        .clipped()
    }
}

func initials(_ name: String) -> String {
    let words = name
        .split { $0 == " " || $0 == "-" || $0 == "_" }
        .filter { $0.contains { $0.isLetter || $0.isNumber } }
    let letters = words.count >= tagLetters
        ? words.prefix(tagLetters).compactMap { $0.first { $0.isLetter || $0.isNumber } }
        : Array(name.filter { $0.isLetter || $0.isNumber }.prefix(tagLetters))
    return String(letters).uppercased()
}
