import KovaCore

private let notInThreads = "This command doesn't work in threads yet."
private let notAnAddress = "Use a room address like #matrix:matrix.org or a matrix.to link."

extension AppState {
    func runCommand(
        _ action: CommandAction,
        room: RoomSummary,
        rootId: String?,
        composer: ComposerModel
    ) -> String? {
        if let right = action.right, !may(right, in: room.id) { return notAllowedHere }
        switch action {
        case .emote(let body):
            if rootId != nil { return notInThreads }
            client.sendEmote(body: body)
        case .text(let body): composer.sendText(body)
        case .randomGif(let tag):
            if rootId != nil { return notInThreads }
            guard let gif = gifs.random(tag) else { return "No favorite GIF matches that tag." }
            gifs.send(gif, .favorites, threadId: nil)
        case .poll(let question): show(.newPoll(composer, question: question))
        case .topic(let topic): client.server(command: .setTopic(roomId: room.id, topic: topic))
        case .nick(let name): client.profile(command: .setName(value: name))
        case .invite(let userId):
            client.server(command: .invite(roomId: room.id, userIds: [userId]))
        case .direct(let userId): client.changeMembership(change: .startDirect(value: userId))
        case .join(let address): if !join(address) { return notAnAddress }
        case .leave: show(.leave(id: room.id, name: room.name, direct: room.isDirect))
        case .kick(let userId): moderate(room.id, userId, .kick)
        case .ban(let userId): moderate(room.id, userId, .ban)
        case .unban(let userId):
            client.server(
                command: .moderate(roomId: room.id, userId: userId, moderation: .unban, reason: nil)
            )
        }
        return nil
    }

    private func moderate(_ roomId: String, _ userId: String, _ moderation: Moderation) {
        show(.reason(.moderate(roomId: roomId, userId: userId, name: userId, moderation: moderation)))
    }
}
