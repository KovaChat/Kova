import KovaCore
import SwiftUI

@MainActor
final class ChatActions {
    let state: AppState
    let chat: ChatModel
    let conversation: Conversation

    init(_ state: AppState, _ chat: ChatModel, _ conversation: Conversation) {
        self.state = state
        self.chat = chat
        self.conversation = conversation
    }

    var files: MediaFiles { state.files }
    var player: ClipPlayer { state.player }
    var inThread: Bool { conversation.rootId != nil }

    func openMenu(_ row: TextRow) { state.show(.menu(row, conversation)) }

    func canReply(_ row: TextRow) -> Bool {
        replyable(row) && canWrite
    }

    var canWrite: Bool { inThread ? may(\.sendMessages) : chat.room.writable }

    func may(_ right: Right) -> Bool { chat.room.may(right) }

    func reply(_ row: TextRow) { conversation.composer.reply(row.message.id) }

    func openProfile(_ message: Message) {
        state.openProfile(message.senderId, message.senderName, message.senderAvatar)
    }

    func jumpTo(_ eventId: String) { conversation.jumpTo(eventId) }

    func react(_ id: MessageId, _ reaction: Reaction) {
        state.client.react(id: id, emoji: Emoji(key: reaction.key, shortcode: nil, media: reaction.media))
    }

    func showReactions(_ message: Message) { state.show(.reactions(message)) }

    func toggleEdits(_ id: MessageId) { chat.toggleEdits(id) }

    func showMedia(_ id: MessageId) { state.client.mediaPreviews(command: .show(id: id, show: true)) }

    func retry(_ id: MessageId) { state.client.message(command: .retry(value: id)) }

    func cancel(_ id: MessageId) { state.client.message(command: .cancel(value: id)) }

    func openThread(_ rootId: String) { chat.openThread(rootId) }

    func view(_ tiles: [AlbumTile], at index: Int = 0, _ spot: PictureSpot? = nil) {
        let people = state.people
        let pages = tiles.map { tile in
            let message = tile.row.message
            return ViewerPage(slide: tile.slide, title: people.name(message.senderId, message.senderName), time: tile.row.time)
        }
        state.show(.viewer(pages, at: index, spot ?? PictureSpot()))
    }

    func useFile(_ media: MediaRef, _ name: String, _ use: Use) { state.files.use(media, name, use) }

    func listen(_ audio: Audio, speed: Float) {
        let key = audio.media.key
        player.wait(for: key)
        player.setSpeed(speed)
        if let file = files.listen(audio.media) { player.opened(key, file) }
    }

    func vote(_ id: MessageId, _ answers: [String]) {
        conversation.composer.poll(.vote(id: id, answers: answers))
    }

    func endPoll(_ id: MessageId) { state.show(.endPoll(id, conversation)) }

    func toggleRun(_ head: String) { conversation.toggleRun(head) }

    func reveal(_ key: String, _ secret: Int) { conversation.reveal(key, secret) }

    func toggleCode(_ key: String, _ block: Int) { conversation.toggleCode(key, block) }

    func copy(_ text: String) { state.copy(text) }

    func showReaders(_ row: TextRow) {
        state.show(.readers(readersOf(conversation.rows, row.message.id.value)))
    }

    func openLink(_ url: String) { state.openLink(url) }
}

private struct ChatActionsKey: EnvironmentKey {
    static let defaultValue: ChatActions? = nil
}

extension EnvironmentValues {
    var chatActions: ChatActions? {
        get { self[ChatActionsKey.self] }
        set { self[ChatActionsKey.self] = newValue }
    }
}

private struct MessageMenuKey: EnvironmentKey {
    static let defaultValue: (() -> Void)? = nil
}

extension EnvironmentValues {
    var messageMenu: (() -> Void)? {
        get { self[MessageMenuKey.self] }
        set { self[MessageMenuKey.self] = newValue }
    }
}

private struct MessageTap: ViewModifier {
    let label: String?
    let enabled: Bool
    let onTap: () -> Void
    @Environment(\.messageMenu) private var menu

    func body(content: Content) -> some View {
        content
            .pressable(enabled: enabled || menu != nil, onLongPress: menu) { if enabled { onTap() } }
            .accessibilityHint(enabled ? label ?? "" : "")
    }
}

extension View {
    func messageTap(_ label: String? = nil, enabled: Bool = true, onTap: @escaping () -> Void) -> some View {
        modifier(MessageTap(label: label, enabled: enabled, onTap: onTap))
    }
}
