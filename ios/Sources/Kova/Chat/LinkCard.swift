import KovaCore
import SwiftUI

private let cardWidth: CGFloat = 420
private let descriptionLines = 3

struct LinkCard: View {
    let preview: Preview
    let row: TextRow
    let onShow: () -> Void
    @Environment(\.chatActions) private var actions

    var body: some View {
        let hidden = preview.media?.hidden == true
        if preview.gif != nil {
            PreviewPicture(preview: preview)
        } else {
            VStack(alignment: .leading, spacing: Sizes.gap / 2) {
                if let site = preview.site { Line(site, style: .small) }
                if let author = preview.author { Line(author, style: .small.with(color: Palette.text)) }
                if let title = preview.title { KovaText(title, style: .strong, lines: 2) }
                if let description = preview.description {
                    KovaText(description, style: .label, lines: descriptionLines)
                }
                if hidden {
                    KovaButton("Show picture", onClick: onShow)
                } else if preview.video == nil, preview.picture != nil || preview.media != nil {
                    PreviewPicture(preview: preview)
                }
                if let video = preview.video { VideoAttachment(video: video, row: row) }
                if let audio = preview.audio { AudioCard(audio: audio) }
                if let action = preview.action {
                    KovaButton(action) { actions?.openLink(preview.url) }
                }
            }
            .padding(Sizes.fieldPadding)
            .frame(maxWidth: cardWidth, alignment: .leading)
            .background(Palette.field, in: Shapes.small)
            .messageTap { actions?.openLink(preview.url) }
            .padding(.top, Sizes.gap / 2)
        }
    }
}

private struct PreviewPicture: View {
    let preview: Preview
    @Environment(\.chatActions) private var actions
    @Environment(\.preferences) private var preferences
    @State private var room = cardWidth

    var body: some View {
        let shown = fit(preview.width, preview.height, maxWidth: min(room, cardWidth))
        let label = preview.gif != nil ? "GIF" : "Picture of the page"
        let open: () -> Void = { actions?.openLink(preview.url) }
        Group {
            if let picture = preview.picture {
                PictureView(picture: picture, animated: preferences?.now.animateGifs != false, contentMode: .fit)
                    .frame(width: shown.width, height: shown.width / shown.ratio)
                    .clipShape(Shapes.small)
                    .messageTap(onTap: open)
                    .accessibilityLabel(label)
            } else if let media = preview.media {
                RemotePicture(
                    media: media, thumbnail: true, width: shown.width, ratio: shown.ratio,
                    label: label, onClick: open
                )
            }
        }
        .measuringRoom($room)
        .padding(.top, Sizes.gap / 2)
    }
}
