import KovaCore
import SwiftUI

private let quickSize: CGFloat = 48
private let quickGlyph: CGFloat = 24

enum MessageAction: CaseIterable {
    case reply, openThread, createThread, edit, showMedia, hideMedia, copyText, selectText, favorite, unfavorite
    case copyEmoji, forward, quote, readers, copyLink, pin, unpin, source, report, delete

    var icon: Icon {
        switch self {
        case .reply: Icons.reply
        case .openThread, .createThread: Icons.thread
        case .edit: Icons.edit
        case .showMedia: Icons.eye
        case .hideMedia: Icons.eyeOff
        case .copyText: Icons.copy
        case .selectText: Icons.copy
        case .favorite: Icons.starOutline
        case .unfavorite: Icons.star
        case .copyEmoji: Icons.imagePlus
        case .forward: Icons.forward
        case .quote: Icons.quote
        case .readers: Icons.checkAll
        case .copyLink: Icons.link
        case .pin: Icons.pin
        case .unpin: Icons.pinOff
        case .source: Icons.source
        case .report: Icons.flag
        case .delete: Icons.delete
        }
    }

    func label(for message: Message) -> String {
        switch self {
        case .showMedia: MediaWords(message.body).show
        case .hideMedia: MediaWords(message.body).hide
        case .reply: "Reply"
        case .openThread: "Open thread"
        case .createThread: "Create thread"
        case .edit: "Edit message"
        case .copyText: "Copy text"
        case .selectText: "Select text"
        case .favorite: "Add to favorite GIFs"
        case .unfavorite: "Remove from favorite GIFs"
        case .copyEmoji: "Copy to pack"
        case .forward: "Forward"
        case .quote: "Quote as image"
        case .readers: "Read by"
        case .copyLink: "Copy message link"
        case .pin: "Pin message"
        case .unpin: "Unpin message"
        case .source: "View source"
        case .report: "Report message"
        case .delete: "Delete message"
        }
    }

    var danger: Bool { self == .report || self == .delete }
}

struct MenuRights {
    var canWrite = true
    var canReact = true
    var canPoll = true
    var canRedactOwn = true
    var canRedact = false
    var canPin = false
    var pinned = false
    var inThread = false
    var favorite: Bool?
}

func replyable(_ row: TextRow) -> Bool {
    if case .redacted = row.message.body { false } else { true }
}

func messageActions(_ row: TextRow, _ rights: MenuRights) -> [MessageAction] {
    let message = row.message
    let sent = message.id.sent
    let deleted = !replyable(row)
    var poll: Poll?
    if case .poll(let value) = message.body { poll = value }
    let hasText = row.text != nil
    var actions: [MessageAction] = []
    if !deleted, rights.canWrite { actions.append(.reply) }
    if sent, !rights.inThread, message.thread != nil {
        actions.append(.openThread)
    } else if sent, !rights.inThread, !deleted, rights.canWrite {
        actions.append(.createThread)
    }
    let mayEdit = poll == nil ? rights.canWrite && hasText : rights.canPoll && poll?.ended == false
    if message.editable, mayEdit { actions.append(.edit) }
    if sent, message.media != .none { actions.append(message.media == .hidden ? .showMedia : .hideMedia) }
    if hasCustomEmoji(row) { actions.append(.copyEmoji) }
    if hasText { actions += [.copyText, .selectText] }
    if let favorite = rights.favorite { actions.append(favorite ? .unfavorite : .favorite) }
    if !deleted, sent { actions.append(.forward) }
    if hasText, rights.canWrite { actions.append(.quote) }
    if sent, row.readByOthers { actions.append(.readers) }
    if sent { actions.append(.copyLink) }
    if sent, rights.canPin, rights.pinned {
        actions.append(.unpin)
    } else if sent, rights.canPin, !deleted {
        actions.append(.pin)
    }
    if sent { actions.append(.source) }
    if !deleted {
        if sent, !message.own { actions.append(.report) }
        if message.own ? !sent || rights.canRedactOwn : rights.canRedact { actions.append(.delete) }
    }
    return actions
}

private func hasCustomEmoji(_ row: TextRow) -> Bool {
    let message = row.message
    if case .image(let image) = message.body, image.sticker { return !image.media.hidden }
    if message.reactions.contains(where: { $0.media?.hidden == false }) { return true }
    if case .text(_, let rich) = message.body {
        return rich.blocks.contains { $0.spans.contains { $0.emoticon != nil } }
    }
    return false
}

struct MessageMenu: View {
    let state: AppState
    let chat: ChatModel
    let row: TextRow
    let conversation: Conversation
    let onClosed: () -> Void

    var body: some View {
        let id = row.message.id
        let gif = gifIn(row.message, row.links.lazy.compactMap { state.previews.get($0)?.gif }.first)
        let rights = MenuRights(
            canWrite: conversation.rootId == nil ? chat.room.writable : chat.room.may(\.sendMessages),
            canReact: chat.room.may(\.react),
            canPoll: chat.room.may(\.sendPolls),
            canRedactOwn: chat.room.may(\.redactOwn),
            canRedact: chat.mayRedactOthers,
            canPin: chat.mayPin,
            pinned: chat.pins.contains(id.value),
            inThread: conversation.rootId != nil,
            favorite: gif.map { state.gifs.isFavorite($0.url) }
        )
        Sheet(onClosed: onClosed) { sheet in
            if rights.canReact, replyable(row) {
                HStack {
                    ForEach(state.emoji.settings.quickReactions, id: \.key) { emoji in
                        QuickTile(label: emoji.shortcode ?? emoji.key) {
                            sheet.close { state.react(id, with: emoji) }
                        } content: {
                            if let media = emoji.media {
                                Emoticon(media: media, alt: emoji.key, size: quickGlyph)
                            } else {
                                Text(verbatim: emoji.key.withColorCross).font(.system(size: quickGlyph))
                            }
                        }
                        Spacer(minLength: 0)
                    }
                    QuickTile(label: "More reactions") {
                        sheet.close {
                            state.show(.picker(PickerTarget(emoji: { state.react(id, with: $0) })))
                        }
                    } content: {
                        Glyph(Icons.add)
                    }
                }
                .padding(.horizontal, Sizes.gap)
                .padding(.bottom, Sizes.gap)
                Separator().padding(.bottom, Sizes.gap / 2)
            }
            let actions = messageActions(row, rights)
            ForEach(actions, id: \.self) { action in
                if action.danger, action == actions.first(where: \.danger) { MenuDivider() }
                MenuRow(action.icon, action.label(for: row.message), danger: action.danger) {
                    sheet.close { act(action, gif) }
                }
            }
        }
    }

    private func act(_ action: MessageAction, _ gif: ChatGif?) {
        let message = row.message
        let id = message.id
        switch action {
        case .reply: conversation.composer.reply(id)
        case .edit:
            if case .poll(let poll) = message.body {
                state.show(.newPoll(conversation.composer, edited: (id, poll)))
            } else {
                conversation.composer.edit(id, plainOf(message))
            }
        case .showMedia, .hideMedia:
            state.client.mediaPreviews(command: .show(id: id, show: action == .showMedia))
        case .openThread, .createThread: chat.openThread(id.value)
        case .copyText: state.copy(plainOf(message))
        case .selectText: state.show(.selectText(plainOf(message)))
        case .pin: state.client.pin(id: id, pinned: true)
        case .unpin: state.client.pin(id: id, pinned: false)
        case .copyLink: state.client.room(command: .makeLink(roomId: chat.room.id, eventId: id.value))
        case .delete: state.show(.reason(.delete(id)))
        case .report:
            state.show(.reason(.report(.message(roomId: chat.room.id, eventId: id.value), name: "this message")))
        case .forward: state.show(.forward(id))
        case .source: state.showSource(id)
        case .quote: quote(row, state, conversation)
        case .favorite, .unfavorite: if let gif { state.gifs.toggleFavorite(gif) }
        case .copyEmoji: state.show(.copyEmoji(customEmoji(message)))
        case .readers: state.show(.readers(readersOf(conversation.rows, id.value)))
        }
    }
}

private struct QuickTile<Content: View>: View {
    let label: String
    let onClick: () -> Void
    @ViewBuilder let content: () -> Content

    var body: some View {
        content()
            .frame(width: quickSize, height: quickSize)
            .background(Palette.field, in: Shapes.small)
            .pressable(action: onClick)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label)
            .accessibilityAddTraits(.isButton)
    }
}

struct SelectTextSheet: View {
    let text: String
    let onClosed: () -> Void

    var body: some View {
        Sheet(title: "Select text", onClosed: onClosed) { _ in
            Text(verbatim: text)
                .type(.body)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(Sizes.gap)
        }
    }
}
