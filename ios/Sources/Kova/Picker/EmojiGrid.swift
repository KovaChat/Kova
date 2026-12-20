import KovaCore
import SwiftUI

private let cellSize: CGFloat = 44
private let glyphSize: CGFloat = 26
private let searchLimit: UInt32 = 90

private struct Spot: Hashable {
    let section: Int
    let key: String
}

private struct Asked: Equatable {
    let settings: EmojiSettings
    let packs: RoomPacks?
    let query: String
}

struct EmojiGrid: View {
    let model: EmojiModel
    let query: String
    let onPick: (Emoji) -> Void
    let onLongPick: (Emoji) -> Void
    @State private var sections: [EmojiSection]?

    var body: some View {
        Group {
            if let sections {
                if sections.isEmpty {
                    Note("No emoji match.").frame(maxHeight: .infinity, alignment: .top)
                } else {
                    Sections(sections: sections, onPick: onPick, onLongPick: onLongPick)
                }
            } else {
                Spinner().frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task(id: Asked(settings: model.settings, packs: model.packs, query: query)) {
            let (settings, packs, wanted) = (model.settings, model.packs, query.trimmed)
            sections = await Task.detached(priority: .userInitiated) {
                if wanted.isEmpty { return emojiSections(settings, packs) }
                let index = EmojiIndex(packs: packs?.packs ?? [], favorites: settings.favorites, tone: settings.skinTone)
                let found = index.search(query: wanted, limit: searchLimit)
                return found.isEmpty ? [] : [EmojiSection(title: "Results", emoji: found, category: nil)]
            }.value
        }
    }
}

private struct Sections: View {
    let sections: [EmojiSection]
    let onPick: (Emoji) -> Void
    let onLongPick: (Emoji) -> Void
    @State private var top: Spot?

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: cellSize), spacing: 0)], spacing: 0) {
                    ForEach(Array(sections.enumerated()), id: \.offset) { index, section in
                        SwiftUI.Section {
                            ForEach(section.emoji, id: \.key) { emoji in
                                EmojiCell(emoji: emoji, size: glyphSize, onClick: { onPick(emoji) }) {
                                    onLongPick(emoji)
                                }
                                .id(Spot(section: index, key: emoji.key))
                            }
                        } header: {
                            SectionLabel(section.title)
                        }
                    }
                }
                .scrollTargetLayout()
            }
            .scrollPosition(id: $top, anchor: .top)
            if sections.count > 1 {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 0) {
                        ForEach(Array(sections.enumerated()), id: \.offset) { index, section in
                            IconButton(iconOf(section), section.title, selected: index == (top?.section ?? 0)) {
                                if let first = section.emoji.first {
                                    top = Spot(section: index, key: first.key)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

struct EmojiCell: View {
    let emoji: Emoji
    let size: CGFloat
    let onClick: () -> Void
    var onLongClick: (() -> Void)?

    var body: some View {
        ZStack {
            if let media = emoji.media {
                Emoticon(media: media, alt: emoji.shortcode ?? "emoji", size: size)
            } else {
                Text(verbatim: emoji.key.withColorCross)
                    .font(.system(size: size))
                    .lineLimit(1)
                    .fixedSize()
            }
        }
        .padding(Sizes.gap / 2)
        .frame(maxWidth: .infinity)
        .aspectRatio(1, contentMode: .fit)
        .contentShape(Rectangle())
        .pressable(onLongPress: onLongClick, action: onClick)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(emoji.shortcode ?? emoji.key)
        .accessibilityAddTraits(.isButton)
    }
}

private func iconOf(_ section: EmojiSection) -> Icon {
    switch section.category {
    case .smileys: Icons.emoji
    case .people: Icons.account
    case .nature: Icons.paw
    case .food: Icons.food
    case .travel: Icons.car
    case .activities: Icons.soccer
    case .objects: Icons.lightbulb
    case .symbols: Icons.heart
    case .flags: Icons.flag
    case nil:
        switch section.title {
        case "Favorites": Icons.star
        case "Recently used": Icons.clock
        default: Icons.package
        }
    }
}
