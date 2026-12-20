import KovaCore

extension AppState {
    func roomEvent(_ event: RoomEvent) {
        manage?.handle(event)
        switch event {
        case .failed(let problem): failed(problem)
        case .preview(let address, let preview):
            if case .roomCard(address) = overlay?.kind { card = preview }
            if case .loaded(let found) = preview { rooms.previewed(address, found) }
        case .versions(let standard, let available):
            advanced = Advanced(standard: standard, available: available)
        case .peeked(let roomId, let page):
            if case .peek(_, let model) = overlay?.kind, model.roomId == roomId { model.handle(page) }
        case .dateFound(let roomId, let answer):
            if case .jumpToDate(let jump) = overlay?.kind, jump.roomId == roomId, let eventId = jump.found(answer) {
                overlay = nil
                jumpTo(roomId, eventId)
            }
        case .link(let value):
            copy(value)
            toasts.info("Link copied.")
        case .upgraded(_, let replacement):
            page = nil
            openWhenJoined(replacement)
        case .reported: toasts.info("Thanks. The admins of your homeserver got your report.")
        default: break
        }
    }

    func profileEvent(_ event: ProfileEvent) {
        switch event {
        case .presence(let value): people.presenceChanged(value)
        case .own(let value):
            people.own = value
            rooms.update {
                $0.own = OwnPerson(
                    userId: value.userId,
                    name: value.name ?? localPart(value.userId),
                    avatar: value.avatar,
                    presence: value.presence,
                    status: value.status
                )
            }
        case .ownStatus(let presence, let status):
            people.own?.presence = presence
            people.own?.status = status
            rooms.update {
                $0.own?.presence = presence
                $0.own?.status = status
            }
        case .support(let value): people.support = value
        case .saved:
            client.profile(command: .loadOwn)
        case .card(let value): people.cardLoaded(value)
        case .failed(let problem): failed(problem)
        }
    }

    func nicknamesChanged(_ nicknames: [String: String]) {
        guard nicknames != people.nicknames else { return }
        people.nicknames = nicknames
        reopenRoom()
    }
}
