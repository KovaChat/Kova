import KovaCore
import SwiftUI

private let searchDelay = Duration.milliseconds(300)
private let shortestSearch = 2
private let checkedAtOnce = 100
private let notInEmail: Set<Character> = [" ", ":", ","]

func emailIn(_ query: String) -> String? {
    guard let at = query.firstIndex(of: "@") else { return nil }
    let name = query[..<at]
    let domain = query[query.index(after: at)...]
    let trimmed = domain.trimmingCharacters(in: CharacterSet(charactersIn: "."))
    let valid = !name.isEmpty && trimmed.contains(".") && domain == Substring(trimmed)
        && !query.contains(where: notInEmail.contains)
    return valid ? query : nil
}

enum InviteContact: Equatable {
    case email(String)
    case phone(String)

    init?(_ typed: String) {
        if let email = emailIn(typed) {
            self = .email(email)
        } else if let digits = phoneNumber(text: typed) {
            self = .phone("+" + digits)
        } else {
            return nil
        }
    }

    var address: String {
        switch self {
        case .email(let address), .phone(let address): address
        }
    }

    var action: String {
        switch self {
        case .email: "Invite by email"
        case .phone: "Invite by phone"
        }
    }

    func invite(to roomId: String) -> IdentityCommand {
        switch self {
        case .email(let email): .inviteEmail(roomId: roomId, email: email)
        case .phone(let phone): .invitePhone(roomId: roomId, phone: phone)
        }
    }
}

private func wholeId(_ query: String) -> Bool {
    guard query.hasPrefix("@"), !query.contains(" "), let colon = query.firstIndex(of: ":") else { return false }
    return query.index(after: colon) < query.endIndex
}

struct InvitePage: View {
    let state: AppState
    let model: ManageModel
    let onBack: () -> Void
    @State private var input = ""
    @State private var request: UInt64 = 0
    @State private var picked: [String] = []

    var body: some View {
        let typed = input.trimmingCharacters(in: .whitespacesAndNewlines)
        let people = candidates(typed, state.directory.found(request))
        let outcomes = Dictionary(model.outcomes.map { ($0.roomId, $0.problem) }) { _, last in last }
        let allowed = state.may(\.invite, in: model.id)
        ListPane(
            "Invite people to \(state.placeName(model.id))",
            onBack: onBack,
            actions: {
                if allowed {
                    KovaButton(
                        picked.isEmpty ? "Invite" : "Invite \(picked.count)",
                        kind: .primary,
                        enabled: !picked.isEmpty
                    ) { state.client.server(command: .invite(roomId: model.id, userIds: picked)) }
                }
            },
            top: {
                if allowed { SearchField(input: $input) }
            }
        ) {
            if allowed, let room = state.rooms.room(model.id), room.encrypted, room.newcomersReadHistory {
                HistoryNote(canChange: state.may(\.setHistory, in: room.id)) {
                    state.page = .roomSettings(id: room.id, back: .invite(id: room.id))
                }
            }
            InviteNote(state: state, model: model, typed: typed, allowed: allowed)
            ForEach(allowed ? people : [], id: \.userId) { person in
                let blocked = blockedLabel(model.known[person.userId])
                let checked = picked.contains(person.userId)
                let problem = outcomes[person.userId] ?? nil
                ListRow(
                    state.people.name(person.userId, person.name),
                    detail: problem?.message ?? person.userId,
                    enabled: blocked == nil,
                    onClick: {
                        guard blocked == nil else { return }
                        if checked {
                            picked.removeAll { $0 == person.userId }
                        } else {
                            picked.append(person.userId)
                            if wholeId(typed) { input = "" }
                        }
                    },
                    leading: { Avatar(person.userId, person.avatar, size: Sizes.avatarTimeline) },
                    trailing: {
                        if let blocked {
                            Line(blocked, style: .label, color: Palette.muted)
                        } else {
                            CheckMark(checked: checked)
                        }
                    }
                )
                .accessibilityAddTraits(checked ? .isSelected : [])
            }
            if allowed, people.isEmpty, InviteContact(typed) == nil {
                Note(
                    typed.isEmpty
                        ? "No suggestions yet. Type a full user ID like @name:example.org."
                        : "No one matches \"\(typed)\". Type a full user ID like @name:example.org to invite someone new."
                )
            }
        }
        .task {
            state.client.loadPeople()
            state.client.server(command: .loadSettings(value: model.id))
            state.client.identity(command: .load)
        }
        .task(id: typed) {
            try? await Task.sleep(for: searchDelay)
            guard !Task.isCancelled else { return }
            if typed.count >= shortestSearch && InviteContact(typed) == nil {
                request = nextRequestId()
                state.client.explore(command: .people(id: request, term: String(typed.drop { $0 == "@" })))
            }
        }
        .onChange(of: people.map(\.userId), initial: true) { _, ids in
            let unknown = Array(ids.filter { model.known[$0] == nil }.prefix(checkedAtOnce))
            if !unknown.isEmpty {
                state.client.server(command: .checkMembers(roomId: model.id, users: unknown))
            }
        }
        .onChange(of: model.outcomes) { _, results in
            let done = Dictionary(results.map { ($0.roomId, $0.problem) }) { _, last in last }
            picked = picked.filter { id in done[id].map { $0 != nil } ?? true }
        }
    }

    private func candidates(_ typed: String, _ found: [Person]) -> [Person] {
        let own = state.rooms.view.own?.userId
        let direct = state.rooms.all.filter { $0.isDirect && !$0.invited }.compactMap { room in
            room.directUser.map { Person(userId: $0, name: room.name, avatar: room.avatar) }
        }
        let byName = state.directory.known.enumerated()
            .sorted { ($0.element.name.lowercased(), $0.offset) < ($1.element.name.lowercased(), $1.offset) }
            .map(\.element)
        let known = (direct + byName).filter { person in
            typed.isEmpty
                || state.people.name(person.userId, person.name).range(of: typed, options: .caseInsensitive) != nil
                || person.name.range(of: typed, options: .caseInsensitive) != nil
                || person.userId.range(of: typed, options: .caseInsensitive) != nil
        }
        let exact = wholeId(typed) ? [Person(userId: typed, name: localPart(typed), avatar: nil)] : []
        return (known + found + exact).distinct(by: \.userId).filter { $0.userId != own }
    }
}

private struct HistoryNote: View {
    let canChange: Bool
    let onChange: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            Note("People you invite can also read older messages of this room.")
                .frame(maxWidth: .infinity, alignment: .leading)
            if canChange { KovaButton("Change", onClick: onChange).padding(.trailing, Sizes.fieldPadding) }
        }
    }
}

private struct InviteNote: View {
    let state: AppState
    let model: ManageModel
    let typed: String
    let allowed: Bool

    var body: some View {
        let what = model.space ? "space" : "room"
        if !allowed {
            Note("You need a higher role to invite people to this \(what). Ask an admin or moderator.")
        } else if let contact = InviteContact(typed) {
            if state.settings.identity?.accepted == true {
                ActionRow(
                    contact.address,
                    detail: "Your identity server gets \(contact.address) and sends the invite.",
                    action: contact.action
                ) { state.client.identity(command: contact.invite(to: model.id)) }
            } else {
                Note("To invite someone by email address or phone number, set up an identity server first, under Being found in Settings.")
            }
        } else if model.space && typed.isEmpty {
            Note("Invites to a space also cover its invite-only rooms.")
        }
    }
}

private func blockedLabel(_ membership: Membership?) -> String? {
    switch membership {
    case nil: nil
    case .joined: "Member"
    case .invited: "Invited"
    case .banned: "Banned"
    case .knocking: "Asked to join"
    }
}
