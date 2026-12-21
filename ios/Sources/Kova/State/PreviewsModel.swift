import KovaCore
import SwiftUI

private let maxKept = 256
private let imageWidth = 1080

struct Preview {
    let url: String
    let site: String?
    let author: String?
    let title: String?
    let description: String?
    let picture: LoadedPicture?
    let media: MediaRef?
    let width: UInt32?
    let height: UInt32?
    let gif: Gif?
    let video: Video?
    let audio: Audio?
    let action: String?
}

@MainActor @Observable
final class PreviewsModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let preferences: Preferences
    @ObservationIgnored private let roomIsEncrypted: () -> Bool
    @ObservationIgnored private var asked: Set<PreviewLink> = []
    private var ready: [PreviewLink: Preview] = [:]

    init(_ client: Client, _ preferences: Preferences, roomIsEncrypted: @escaping () -> Bool) {
        self.client = client
        self.preferences = preferences
        self.roomIsEncrypted = roomIsEncrypted
    }

    func get(_ link: PreviewLink) -> Preview? { preferences.now.linkPreviews ? ready[link] : nil }

    func load(_ link: PreviewLink) {
        guard preferences.now.linkPreviews, !asked.contains(link), parseLink(link: link.url) == nil else {
            return
        }
        if asked.count > maxKept {
            asked.removeAll()
            ready.removeAll()
        }
        asked.insert(link)
        client.gifs(command: .loadEmbed(value: link))
    }

    func embedLoaded(_ link: PreviewLink, _ embed: Embed?) {
        guard let embed else {
            if !roomIsEncrypted() || preferences.now.encryptedLinkPreviews {
                client.previewLink(link: link)
            }
            return
        }
        Task {
            let image = embed.image
            let picture = await Task.detached { image.flatMap { decode($0, width: imageWidth) } }.value
            ready[link] = Preview(
                url: embed.url,
                site: embed.site,
                author: nil,
                title: embed.title,
                description: embed.description,
                picture: picture,
                media: nil,
                width: embed.width > 0 ? embed.width : nil,
                height: embed.height > 0 ? embed.height : nil,
                gif: picture == nil ? nil : gif(embed),
                video: embed.video,
                audio: nil,
                action: nil
            )
        }
    }

    func linkPreviewed(_ link: PreviewLink, _ preview: LinkPreview?) {
        guard let preview else { return }
        ready[link] = Preview(
            url: link.url,
            site: preview.site,
            author: preview.author,
            title: preview.title,
            description: preview.description,
            picture: nil,
            media: preview.image,
            width: preview.width,
            height: preview.height,
            gif: nil,
            video: preview.video,
            audio: preview.audio,
            action: preview.action
        )
    }

    private func gif(_ embed: Embed) -> Gif? {
        guard embed.mediaOnly, let source = embed.imageUrl else { return nil }
        return Gif(
            url: embed.url,
            src: source,
            width: embed.width,
            height: embed.height,
            klipySlug: nil,
            unavailable: false,
            encrypted: nil
        )
    }
}
