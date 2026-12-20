import KovaCore
import SwiftUI

struct WaitingPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void
    @State private var input = ""

    var body: some View {
        let query = input.trimmingCharacters(in: .whitespacesAndNewlines)
        let asking = (model.people[.knocking] ?? []).matching(state, query)
        let invited = (model.people[.invited] ?? []).matching(state, query)
        let roles = model.roles
        let mayDecline = state.may(\.kick, in: model.id)
        let mayInvite = state.may(\.invite, in: model.id)
        ListPane(
            "Invites",
            detail: "People who were invited and have not answered yet.",
            onBack: back,
            actions: { InviteButton(state: state, model: model) },
            top: { SearchField(input: $input) }
        ) {
            if asking.isEmpty && invited.isEmpty { Note("No pending invites.") }
            if !asking.isEmpty {
                SectionLabel("Asked to join")
                ForEach(asking, id: \.userId) { person in
                    WaitingRow(state: state, person: person, detail: person.reason.map { "Asks to join: \($0)" } ?? "Asks to join") {
                        if mayDecline { KovaButton("Decline", kind: .quiet) { decline(person) } }
                        if mayInvite {
                            KovaButton("Let in") {
                                state.client.server(command: .invite(roomId: model.id, userIds: [person.userId]))
                            }
                        }
                    }
                }
            }
            if !invited.isEmpty {
                SectionLabel("Invited")
                ForEach(invited, id: \.userId) { person in
                    let allowed = roles.map { mayDecline && person.powerLevel < $0.ownLevel } ?? false
                    WaitingRow(state: state, person: person, detail: person.userId) {
                        if allowed { KovaButton("Withdraw") { decline(person) } }
                    }
                }
            }
        }
    }

    private func decline(_ person: ServerMember) {
        model.send(.moderate(roomId: model.id, userId: person.userId, moderation: .kick, reason: nil))
    }
}

struct BansPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void
    @State private var input = ""

    var body: some View {
        let query = input.trimmingCharacters(in: .whitespacesAndNewlines)
        let banned = (model.people[.banned] ?? []).matching(state, query)
        let allowed = state.may(\.unban, in: model.id)
        ListPane(
            "Banned people",
            detail: "They can't join this \(model.space ? "space" : "room") until you unban them.",
            onBack: back,
            top: { SearchField(input: $input) }
        ) {
            if banned.isEmpty { Note("No one is banned.") }
            ForEach(banned, id: \.userId) { person in
                WaitingRow(state: state, person: person, detail: person.reason ?? "No reason given") {
                    if allowed {
                        KovaButton("Unban") {
                            model.send(.moderate(roomId: model.id, userId: person.userId, moderation: .unban, reason: nil))
                        }
                    }
                }
            }
        }
    }
}
