import KovaCore
import SwiftUI

private let cardWidth: CGFloat = 420

struct MessageText: View {
    let row: TextRow
    let opened: Opened
    @Environment(\.chatActions) private var actions
    @Environment(\.previews) private var previews

    private var color: Color {
        switch row.message.state {
        case .sending: Palette.dim
        case .failed: Palette.error
        case .sent: row.message.notice ? Palette.textSecondary : Palette.text
        }
    }

    var body: some View {
        let preview = row.links.count == 1 ? previews?.get(row.links[0]) : nil
        let onlyLink = preview?.gif != nil
            && plainOf(row.message).trimmingCharacters(in: .whitespacesAndNewlines) == preview?.url
        VStack(alignment: .leading, spacing: 0) {
            if let text = row.text, !onlyLink {
                RichTextView(
                    text: text,
                    opened: opened,
                    style: .body.with(color: color),
                    onReveal: { actions?.reveal(row.key, $0) },
                    onToggleCode: { actions?.toggleCode(row.key, $0) },
                    onCopy: { actions?.copy($0) }
                )
            }
        }
        .task(id: row.links) { row.links.forEach { previews?.load($0) } }
    }
}

struct LinkPreviewCards: View {
    let row: TextRow
    @Environment(\.chatActions) private var actions
    @Environment(\.previews) private var previews

    var body: some View {
        ForEach(row.links, id: \.self) { link in
            if let preview = previews?.get(link) {
                LinkCard(preview: preview, row: row) { actions?.showMedia(row.message.id) }
            }
        }
    }
}

struct MessageContent: View {
    let row: TextRow
    let opened: Opened
    @Environment(\.chatActions) private var actions

    private var message: Message { row.message }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if case .gallery(let gallery) = message.body {
                GalleryView(row: row, gallery: gallery)
                MessageText(row: row, opened: opened).padding(.top, row.text == nil ? 0 : albumGap)
            } else {
                MessageText(row: row, opened: opened)
                bodyView
            }
            LinkPreviewCards(row: row)
        }
    }

    @ViewBuilder private var bodyView: some View {
        switch message.body {
        case .text, .gallery: EmptyView()
        case .image where message.media == .hidden, .video where message.media == .hidden:
            HiddenMedia(message: message)
        case .image(let image): PictureAttachment(image: image, row: row)
        case .video(let video): VideoAttachment(video: video, row: row)
        case .audio(let audio): AudioCard(audio: audio)
        case .file(let file): FileCard(file: file)
        case .poll(let poll): PollCard(poll: poll, id: message.id, own: message.own)
        case .location(let place, let text):
            Card(
                icon: Icons.mapMarker,
                title: text,
                detail: "Opens openstreetmap.org in your browser, which then knows the place",
                onClick: place.map { place in { actions?.openLink(mapLink(place)) } }
            )
        case .undecryptable(let reason): KovaText(undecryptableText(reason), color: Palette.muted)
        case .redacted(let deletion): KovaText(deletedText(deletion), color: Palette.muted)
        case .unsupported: KovaText("Kova can't show this message.", color: Palette.muted)
        }
    }

    private func deletedText(_ deletion: Deletion) -> String {
        let by = deletion.by.flatMap { $0 == message.senderId ? nil : $0 }
        let text = by.map { "Deleted by \(localPart($0))." }
            ?? (message.own ? "You deleted this message." : "Message deleted.")
        let reason = deletion.reason?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return reason.isEmpty ? text : "\(text) Reason: \(reason)"
    }
}

struct FileCard: View {
    let file: KovaCore.File
    @Environment(\.chatActions) private var actions

    var body: some View {
        let progress = actions?.files.loading[file.media.key]
        let detail = progress.map { "Loading \(Int($0 * 100))%" } ?? sizeLabel(file.size)
        Card(
            icon: Icons.file,
            title: file.name,
            detail: detail,
            onClick: { actions?.useFile(file.media, file.name, .open) }
        ) {
            IconButton(Icons.download, "Download \(file.name)") {
                actions?.useFile(file.media, file.name, .save)
            }
        }
    }
}

struct Card<Trailing: View>: View {
    let icon: Icon
    let title: String
    let detail: String
    let onClick: (() -> Void)?
    let trailing: Trailing

    init(
        icon: Icon,
        title: String,
        detail: String,
        onClick: (() -> Void)?,
        @ViewBuilder trailing: () -> Trailing = { EmptyView() }
    ) {
        self.icon = icon
        self.title = title
        self.detail = detail
        self.onClick = onClick
        self.trailing = trailing()
    }

    var body: some View {
        let card = HStack(spacing: Sizes.fieldPadding) {
            Glyph(icon)
            VStack(alignment: .leading, spacing: 0) {
                KovaText(title, lines: 2)
                if !detail.isEmpty { KovaText(detail, style: .small) }
            }
            .padding(.vertical, Sizes.gap)
            .padding(.trailing, Sizes.fieldPadding)
            .frame(maxWidth: .infinity, alignment: .leading)
            trailing
        }
        .padding(.leading, Sizes.fieldPadding)
        .frame(maxWidth: cardWidth, minHeight: Sizes.row, alignment: .leading)
        .background(Palette.field, in: Shapes.small)
        .padding(.top, Sizes.gap / 2)
        if let onClick { card.messageTap(onTap: onClick) } else { card }
    }
}
