import KovaCore
import SwiftUI

private let shownRules = 100
private let suggestedList = "#community-moderation-effort-bl:neko.dev"
private let kinds: [(PolicyKind, String)] = [
    (.user, "@name:example.org"),
    (.room, "!room:example.org"),
    (.homeserver, "example.org"),
]

struct BlockListsPage: View {
    let state: AppState
    let back: () -> Void
    @State private var open: String?
    @State private var last: String?

    var body: some View {
        let shown = open ?? last
        SlidingPane(open: open != nil, onClose: { open = nil }) {
            BlockLists(state: state, back: back) { open = $0 }
        } above: {
            if let list = state.settings.policies?.lists.first(where: { $0.roomId == shown }) {
                BlockListPage(state: state, list: list) { open = nil }
            }
        }
        .onChange(of: open) { _, now in if let now { last = now } }
    }
}

private struct BlockLists: View {
    let state: AppState
    let back: () -> Void
    let onOpen: (String) -> Void
    @State private var address = ""
    @State private var name = ""

    var body: some View {
        let policies = state.settings.policies
        SettingsPage(
            "Block lists",
            hint: "Shared lists of people, rooms and homeservers. Messages and invites of blocked people are hidden.",
            onBack: back
        ) {
            let lists = policies?.lists ?? []
            SettingsGroup(lists.isEmpty ? "Suggested" : "Your lists") {
                if lists.isEmpty {
                    ActionRow(
                        "Community Moderation Effort",
                        detail: "A list that many communities share, at \(suggestedList).",
                        action: "Follow",
                        primary: true
                    ) { state.followList(suggestedList) }
                }
                ForEach(lists, id: \.roomId) { shown in
                    let count = policies?.rules.filter { $0.listId == shown.roomId }.count ?? 0
                    ActionRow(
                        shown.name,
                        detail: count == 0 ? "No rules" : count == 1 ? "1 rule" : "\(count) rules",
                        action: shown.canEdit ? "Edit" : "Show"
                    ) { onOpen(shown.roomId) }
                    KovaButton("Stop using", kind: .quiet) {
                        state.client.policy(command: .unsubscribe(value: shown.roomId))
                    }
                }
            }
            SettingsGroup("Add a list") {
                ListRow("Follow a list", detail: "Joins the room of the list, so its rules stay up to date.")
                Field(text: $address, "#list:example.org", keyboard: .url, onDone: follow) {
                    KovaButton("Follow", onClick: follow)
                }
                ListRow("Make your own", detail: "Only you can change it, until you invite others to its room.")
                Field(text: $name, "Name of the list", onDone: create) {
                    KovaButton("Create", onClick: create)
                }
            }
        }
    }

    private func follow() {
        let wanted = address.trimmed
        if wanted.hasPrefix("#") || wanted.hasPrefix("!") || wanted.contains("matrix.to/") {
            state.followList(wanted)
            address = ""
        } else {
            state.toasts.error("Enter the address of a list, like #list:example.org.")
        }
    }

    private func create() {
        guard !name.trimmed.isEmpty else { return }
        state.client.policy(command: .create(name: name.trimmed))
        name = ""
    }
}

private struct BlockListPage: View {
    let state: AppState
    let list: PolicyList
    let back: () -> Void
    @State private var filter = ""
    @State private var entity = ""
    @State private var reason = ""
    @State private var kind = 0

    var body: some View {
        let wanted = filter.trimmed
        let rules = (state.settings.policies?.rules ?? []).filter {
            $0.listId == list.roomId && (wanted.isEmpty || $0.entity.localizedCaseInsensitiveContains(wanted))
        }
        SettingsPage(list.name, hint: nil, onBack: back) {
            if list.canEdit {
                SettingsGroup("Add a rule") {
                    ListRow("What to block", detail: "Use * for any text, like *.example.org.")
                    ChoiceBar(labels: kinds.map { label($0.0) }, selected: kind) { kind = $0 }
                    Field(text: $entity, kinds[kind].1, keyboard: .url)
                    Field(text: $reason, "Reason").padding(.vertical, Sizes.gap)
                    KovaButton("Add", kind: .primary, onClick: add)
                }
            }
            SettingsGroup("Rules") {
                Field(text: $filter, "Filter the rules", keyboard: .search)
                if rules.isEmpty {
                    Note(wanted.isEmpty ? "This list has no rules yet." : "No rule matches.")
                }
                ForEach(rules.prefix(shownRules), id: \.key) { rule in
                    let detail = ([label(rule.kind)] + [rule.reason].compactMap(\.self))
                        .joined(separator: ", ")
                    if list.canEdit {
                        ActionRow(rule.entity, detail: detail, action: "Remove") {
                            state.client.policy(command: .removeRule(value: rule))
                        }
                    } else {
                        ListRow(rule.entity, detail: detail)
                    }
                }
                if rules.count > shownRules {
                    Note("Showing \(shownRules) of \(rules.count). Type to find the others.")
                }
            }
        }
    }

    private func add() {
        guard !entity.trimmed.isEmpty else { return }
        state.client.policy(
            command: .addRule(
                listId: list.roomId, kind: kinds[kind].0, entity: entity.trimmed, reason: reason.trimmed
            )
        )
        entity = ""
        reason = ""
    }
}

private func label(_ kind: PolicyKind) -> String {
    switch kind {
    case .user: "Person"
    case .room: "Room"
    case .homeserver: "Homeserver"
    }
}

extension AppState {
    func followList(_ address: String) {
        if let known = rooms.find(address) {
            client.policy(command: .subscribe(value: known))
        } else {
            followed = address
            client.changeMembership(change: .joinAddress(value: address))
        }
    }
}
