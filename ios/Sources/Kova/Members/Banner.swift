import KovaCore
import SwiftUI

private let ratio: CGFloat = 3
private let pictureWidth = 800

struct Banner: View {
    let media: MediaRef
    var rounded = true
    @Environment(\.pictures) private var pictures

    var body: some View {
        Palette.field
            .aspectRatio(ratio, contentMode: .fit)
            .overlay {
                if let pictures {
                    Loaded(store: pictures, media: media, variant: true, width: pictureWidth) { slot in
                        if let picture = slot.picture { PictureView(picture: picture, animated: false) }
                    }
                }
            }
            .clipShape(rounded ? AnyShape(Shapes.panel) : AnyShape(Rectangle()))
            .accessibilityHidden(true)
    }
}
