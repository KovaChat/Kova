import CoreText
import KovaCore
import SwiftUI

let emojiCategories: [EmojiCategory] = [
    .smileys, .people, .nature, .food, .travel, .activities, .objects, .symbols, .flags,
]

@MainActor @Observable
final class EmojiModel {
    @ObservationIgnored private let client: Client
    var settings = EmojiSettings(favorites: [], recent: [], quickReactions: [], skinTone: 0)
    private(set) var packs: RoomPacks?
    @ObservationIgnored let images: Pictures
    @ObservationIgnored private var roomId: String?
    @ObservationIgnored private var requested = false

    init(_ client: Client) {
        self.client = client
        images = Pictures { media, _ in client.emoji(command: .loadImage(value: media)) }
    }

    func setRoom(_ id: String?) {
        guard id != roomId else { return }
        roomId = id
        packs = nil
        requested = false
    }

    func ensurePacks() {
        guard let roomId, !requested else { return }
        requested = true
        client.emoji(command: .loadPacks(value: roomId))
    }

    func handle(_ event: EmojiEvent) {
        switch event {
        case .settings(let value): settings = value
        case .packs(let id, let found): if id == roomId { packs = found }
        case .packsChanged:
            if requested {
                requested = false
                ensurePacks()
            }
        case .image(let key, let bytes): images.finished(key, false, bytes)
        default: break
        }
    }

    func used(_ emoji: Emoji) { client.emoji(command: .used(value: emoji)) }

    func setFavorite(_ emoji: Emoji, _ on: Bool) {
        client.emoji(command: .setFavorite(emoji: emoji, on: on))
    }

    func setTone(_ tone: UInt8) { client.emoji(command: .setSkinTone(value: tone)) }

    func isFavorite(_ emoji: Emoji) -> Bool { settings.favorites.contains { $0.key == emoji.key } }

    func sticker(_ key: String) -> Sticker? {
        packs?.stickers.lazy.compactMap { pack in pack.stickers.first { $0.emoji.key == key } }.first
    }
}

struct EmojiSection: Equatable {
    let title: String
    let emoji: [Emoji]
    let category: EmojiCategory?
}

func emojiSections(_ settings: EmojiSettings, _ packs: RoomPacks?) -> [EmojiSection] {
    var sections = [
        EmojiSection(title: "Favorites", emoji: settings.favorites, category: nil),
        EmojiSection(title: "Recently used", emoji: settings.recent, category: nil),
    ]
    sections += (packs?.packs ?? []).map {
        EmojiSection(title: $0.name ?? "Your emoji", emoji: $0.emoji, category: nil)
    }
    sections += emojiCategories.map {
        EmojiSection(
            title: titleOf($0), emoji: categoryEmoji(category: $0, tone: settings.skinTone), category: $0
        )
    }
    return sections.map(drawable).filter { !$0.emoji.isEmpty }
}

private let emojiFont = CTFontCreateWithName("AppleColorEmoji" as CFString, 20, nil)
private let drawnLock = NSLock()
nonisolated(unsafe) private var drawn: [String: Bool] = [:]

func isDrawn(_ emoji: String) -> Bool {
    drawnLock.lock()
    defer { drawnLock.unlock() }
    if let known = drawn[emoji] { return known }
    let line = CTLineCreateWithAttributedString(
        NSAttributedString(string: emoji, attributes: [.font: emojiFont])
    )
    let runs = CTLineGetGlyphRuns(line) as? [CTRun] ?? []
    let result = CTLineGetGlyphCount(line) == 1 && runs.count == 1 && usesEmojiFont(runs[0])
    drawn[emoji] = result
    return result
}

private func usesEmojiFont(_ run: CTRun) -> Bool {
    let attributes = CTRunGetAttributes(run) as NSDictionary
    return (attributes[NSAttributedString.Key.font] as? UIFont)?.fontName == "AppleColorEmoji"
}

private func drawable(_ section: EmojiSection) -> EmojiSection {
    let known = section.emoji.filter { $0.media != nil || isDrawn($0.key) }
    guard known.count != section.emoji.count else { return section }
    return EmojiSection(title: section.title, emoji: known, category: section.category)
}

func titleOf(_ category: EmojiCategory) -> String {
    switch category {
    case .smileys: "Smileys and emotion"
    case .people: "People and body"
    case .nature: "Animals and nature"
    case .food: "Food and drink"
    case .travel: "Travel and places"
    case .activities: "Activities"
    case .objects: "Objects"
    case .symbols: "Symbols"
    case .flags: "Flags"
    }
}

func insertedText(_ emoji: Emoji) -> String {
    if emoji.media != nil, let shortcode = emoji.shortcode { return ":\(shortcode): " }
    return emoji.key
}
