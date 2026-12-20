import KovaCore
import SwiftUI

extension AppState {
    func open(_ row: SidebarRow) {
        switch row {
        case .room(let room): openRoom(room.id)
        case .caller(let caller): openRoom(caller.roomId)
        case .inbox: page = .inbox
        case .devices: page = .myDevices
        case .invites: page = .invites
        case .parent(let space, _):
            let via = space.via.map { "via=\($0)" }.joined(separator: "&")
            join("https://matrix.to/#/\(space.id)?\(via)")
        case .header, .category: break
        }
    }

    @discardableResult
    func join(_ address: String) -> Bool {
        let wanted = address.trimmingCharacters(in: .whitespacesAndNewlines)
        if wanted.hasPrefix("@") {
            client.changeMembership(change: .startDirect(value: wanted))
            return true
        }
        var known = wanted.hasPrefix("#") || wanted.hasPrefix("!")
        if case .room = parseLink(link: wanted) { known = true }
        if known { rooms.joinAddress(wanted) }
        return known
    }

    func lookAt(_ address: String) -> Bool {
        if parseLink(link: address) != nil {
            openLink(address)
        } else if address.hasPrefix("#") || address.hasPrefix("!") {
            openAddress(address, address)
        } else {
            return false
        }
        return true
    }

    func openLink(_ url: String) {
        switch parseLink(link: url) {
        case .user(let userId): openProfile(userId, localPart(userId), nil)
        case .room(let address): openAddress(address, url)
        case .message(let address, let eventId):
            if let known = rooms.find(address) { jumpTo(known, eventId) } else { openAddress(address, url) }
        case nil: openBrowser(url)
        }
    }

    func openBrowser(_ url: String) {
        guard let address = URL(string: url),
              ["https", "http", "mailto"].contains(address.scheme?.lowercased())
        else {
            toasts.error("Kova doesn't open this kind of link.")
            return
        }
        UIApplication.shared.open(address) { opened in
            if !opened {
                Task { @MainActor in
                    self.toasts.error("There is no app on this phone that opens this link.")
                }
            }
        }
    }

    func openAddress(_ address: String, _ url: String) {
        if let known = rooms.find(address) {
            openWhenJoined(known)
        } else {
            card = nil
            show(.roomCard(address: url))
            client.room(command: .preview(value: url))
        }
    }

    func jumpTo(_ roomId: String, _ eventId: String) {
        openWhenJoined(roomId)
        if let open = chatOf(roomId) {
            open.show(nil)
            open.main.jumpTo(eventId)
        }
    }

    func openRoom(_ id: String) {
        guard let room = rooms.room(id), !room.invited else {
            pendingOpen = id
            rooms.join(id)
            return
        }
        if room.knocked || chat?.room.id == id { return }
        chat?.storeDrafts()
        let builder = RowBuilder(
            clock: clock,
            preparer: TextPreparer(nicknames: people.nicknames),
            nicknames: people.nicknames
        )
        chat = ChatModel(client, room, composer: makeComposer, builder: builder)
        rooms.update { $0.openRoom = id }
        emoji.setRoom(id)
        client.openRoom(roomId: id)
        client.loadMembers(roomId: id)
        if let partner = room.partner { transfersSeen(partner) }
    }

    func reopenRoom() {
        if let open = chat {
            closeRoom()
            openRoom(open.room.id)
        }
    }

    func closeRoom() {
        player.stop()
        chat?.storeDrafts()
        chat?.discardVoice()
        files.close()
        chat = nil
        rooms.update { $0.openRoom = nil }
        client.closeRoom()
    }

    func openWhenJoined(_ id: String) {
        if let room = rooms.room(id), !room.invited {
            pendingOpen = nil
            if room.isSpace { rooms.select(.space(id)) } else { openRoom(id) }
        } else {
            pendingOpen = id
        }
    }

    private func makeComposer(_ roomId: String, _ rootId: String?) -> ComposerModel {
        ComposerModel(
            client,
            toasts,
            roomId: roomId,
            rootId: rootId,
            completer: Completer(
                people: people,
                rooms: rooms,
                emoji: emoji,
                members: { [weak self] in self?.chat?.members }
            ),
            run: { [weak self] action, composer in
                guard let self, let chat else { return nil }
                return runCommand(action, room: chat.room, rootId: rootId, composer: composer)
            },
            decide: { [weak self] files, composer, send in self?.decide(files, in: composer, send: send) }
        )
    }
}
