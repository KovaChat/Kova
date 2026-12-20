import KovaCore
import SwiftUI

private let notEncrypted =
    "That room is not encrypted. The homeserver and everyone in it can read this."

extension AppState {
    func react(_ id: MessageId, with reaction: Emoji) {
        emoji.used(reaction)
        client.react(id: id, emoji: reaction)
    }

    func openSearch(_ open: ChatModel) {
        open.show(.search(SearchModel(client, rooms, people, roomId: open.room.id)))
    }

    func showSource(_ id: MessageId) {
        source = nil
        show(.source(id))
        client.message(command: .loadSource(value: id))
    }

    func forward(_ id: MessageId, to room: RoomSummary) {
        let send = { self.client.forward(id: id, roomId: room.id) }
        if chat?.room.encrypted == true, !room.encrypted {
            show(
                .confirm(
                    title: "Forward to a room without encryption?",
                    accept: "Forward",
                    hint: notEncrypted,
                    onAccept: send
                )
            )
        } else {
            send()
        }
    }

    func sendGif(_ gif: Gif, _ view: GifView, _ room: RoomSummary, _ conversation: Conversation) {
        let send = {
            self.gifs.send(gif, view, threadId: conversation.rootId)
            conversation.composer.sentElsewhere()
        }
        if gif.encrypted != nil, !room.encrypted {
            show(
                .confirm(
                    title: "Send to a room without encryption?",
                    accept: "Send",
                    hint: notEncrypted,
                    onAccept: send
                )
            )
        } else {
            send()
        }
    }
}
