import KovaCore
import SwiftUI

private let limit: UInt32 = 8

enum CompletionItem {
    case command(SlashCommand)
    case person(Suggestion)
    case symbol(Emoji)

    var insert: String {
        switch self {
        case .command(let command): command.insertText
        case .person(let suggestion): mentionText(mention: suggestion.mention) + " "
        case .symbol(let emoji):
            insertedText(emoji).trimmingCharacters(in: .whitespaces) + " "
        }
    }
}

struct Completion {
    let units: Int
    let items: [CompletionItem]
}

@MainActor
final class Completer {
    private let people: PeopleModel
    private let rooms: RoomsModel
    private let emoji: EmojiModel
    private let members: () -> MembersModel?
    private var peopleIndex: (key: [String], index: PeopleIndex)?
    private var roomIndex: (key: [String], index: RoomIndex)?
    private var emojiIndex: (key: [String], index: EmojiIndex)?

    init(people: PeopleModel, rooms: RoomsModel, emoji: EmojiModel, members: @escaping () -> MembersModel?) {
        self.people = people
        self.rooms = rooms
        self.emoji = emoji
        self.members = members
    }

    var tone: UInt8 { emoji.settings.skinTone }

    func complete(_ before: String, roomId: String) async -> Completion? {
        if let query = commandQuery(before: before) {
            return completion(query.units, allowedCommands(query.text, rooms.room(roomId)?.rights).map { .command($0) })
        }
        if let query = mentionQuery(before: before) {
            let found: [Suggestion]
            if query.rooms {
                found = await findRooms(query.text, roomId)
            } else {
                members()?.suggest(query.text, people.nicknames)
                found = await findPeople(query.text, rooms.room(roomId)?.rights)
            }
            return completion(query.units, found.map { .person($0) })
        }
        guard let query = shortcodeQuery(before: before) else { return nil }
        emoji.ensurePacks()
        let packs = emoji.packs?.packs ?? []
        let favorites = emoji.settings.favorites
        let key = packs.map(\.id) + favorites.map(\.key) + ["\(tone)"]
        let index: EmojiIndex
        if let kept = emojiIndex, kept.key == key {
            index = kept.index
        } else {
            index = EmojiIndex(packs: packs, favorites: favorites, tone: tone)
            emojiIndex = (key, index)
        }
        let text = query.text
        let found = await Task.detached { index.search(query: text, limit: limit) }.value
        return completion(query.units, found.map { .symbol($0) })
    }

    private func findPeople(_ text: String, _ rights: RoomRights?) async -> [Suggestion] {
        let model = members()
        let listed = model?.suggestable() ?? []
        let names = people.nicknames
        let everyone = rights?.mentionRoom ?? (model?.listing?.canMentionRoom == true)
        let key = listed.map(\.userId) + names.map { "\($0.key)=\($0.value)" }.sorted() + ["\(everyone)"]
        let index: PeopleIndex
        if let kept = peopleIndex, kept.key == key {
            index = kept.index
        } else {
            index = PeopleIndex(members: listed, nicknames: names, ownUser: people.userId, canMentionRoom: everyone)
            peopleIndex = (key, index)
        }
        return await Task.detached { index.search(query: text) }.value
    }

    private func findRooms(_ text: String, _ current: String) async -> [Suggestion] {
        let listed = rooms.all
        let spaces = rooms.spaces
        let key = listed.map { "\($0.id)\($0.name)" } + spaces.map(\.id)
        let index: RoomIndex
        if let kept = roomIndex, kept.key == key {
            index = kept.index
        } else {
            index = RoomIndex(rooms: listed, spaces: spaces)
            roomIndex = (key, index)
        }
        return await Task.detached { index.search(query: text, current: current) }.value
    }

    private func completion(_ units: UInt32, _ items: [CompletionItem]) -> Completion? {
        items.isEmpty ? nil : Completion(units: Int(units), items: items)
    }
}

func allowedCommands(_ query: String, _ rights: RoomRights?) -> [SlashCommand] {
    matchingCommands(query: query).filter { $0.allowed(rights) }
}

struct CompletionList: View {
    let completion: Completion
    let onPick: (CompletionItem) -> Void
    private let maxHeight: CGFloat = 260

    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                ForEach(Array(completion.items.enumerated()), id: \.offset) { _, item in
                    row(item).pressable { onPick(item) }
                }
            }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: maxHeight)
        .fixedSize(horizontal: false, vertical: true)
        .background(Palette.surface, in: Shapes.panel)
        .overlay { Shapes.panel.strokeBorder(Palette.popoverLine, lineWidth: Sizes.line) }
        .padding(.horizontal, Sizes.gap)
        .padding(.bottom, Sizes.gap / 2)
    }

    @ViewBuilder private func row(_ item: CompletionItem) -> some View {
        HStack(spacing: Sizes.fieldPadding) {
            switch item {
            case .command(let command):
                VStack(alignment: .leading, spacing: 0) {
                    Line("/\(command.name) \(command.usage)".trimmingCharacters(in: .whitespaces))
                    Line(command.description, style: .small)
                }
                .padding(.vertical, Sizes.gap / 2)
            case .person(let suggestion):
                if let id = suggestion.id {
                    Avatar(id, suggestion.avatar, size: Sizes.avatarList)
                } else {
                    Glyph(Icons.mention)
                }
                Line(suggestion.label)
                Line(suggestion.detail, style: .small)
            case .symbol(let emoji):
                Group {
                    if let media = emoji.media {
                        Emoticon(media: media, alt: emoji.shortcode ?? emoji.key, size: Sizes.avatarSmall)
                    } else {
                        Text(verbatim: emoji.key).font(.system(size: Sizes.avatarSmall))
                    }
                }
                .frame(width: Sizes.avatarTimeline, height: Sizes.avatarTimeline)
                Line(emoji.shortcode.map { ":\($0.trimmingCharacters(in: CharacterSet(charactersIn: ":"))):" } ?? emoji.key)
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .frame(minHeight: Sizes.row)
        .accessibilityElement(children: .combine)
    }
}
