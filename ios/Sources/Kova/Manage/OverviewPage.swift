import KovaCore
import SwiftUI

private let topicLines = 1...6
private let histories: [(history: History, title: String)] = [
    (.anyone, "Anyone"),
    (.members, "Members"),
    (.sinceInvited, "Since invited"),
    (.sinceJoined, "Since joined"),
]

struct OverviewPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void

    var body: some View {
        SettingsPage(
            "Overview",
            hint: "The name, topic and image of this \(model.space ? "space" : "room"), and who can join it.",
            onBack: back
        ) {
            if let settings = model.settings {
                Repairs(state: state, model: model, settings: settings)
                Overview(state: state, model: model, settings: settings).id(settings.content)
            } else {
                Note("Loading the settings.")
            }
        }
    }
}

private struct Overview: View {
    let state: AppState
    let model: ManageModel
    let settings: RoomSettings
    @State private var name: String
    @State private var topic: String
    @State private var draft: SettingsDraft
    @State private var picking = false

    init(state: AppState, model: ManageModel, settings: RoomSettings) {
        self.state = state
        self.model = model
        self.settings = settings
        _name = State(initialValue: settings.name)
        _topic = State(initialValue: settings.topic)
        _draft = State(initialValue: SettingsDraft(settings))
    }

    var body: some View {
        let update = update
        let changed = update != SettingsDraft(settings).update(settings.name, settings.topic)
        if changed { SaveRow(onSave: { save(update) }, onReset: reset) }
        SettingsGroup("Image") { picture }
        SettingsGroup(settings.isSpace ? "Space name" : "Room name") {
            if may(\.setName) { Field(text: $name, "Name") } else { ListRow(settings.name.isEmpty ? "No name" : settings.name) }
        }
        SettingsGroup("Topic") {
            if may(\.setTopic) {
                Field(text: $topic, "What is it about?", lines: topicLines)
            } else {
                ListRow(settings.topic.isEmpty ? "No topic" : settings.topic, titleLines: topicLines.upperBound)
            }
        }
        SettingsGroup("Who can join") { access }
        SettingsGroup("Who can read old messages") {
            ForEach(histories, id: \.title) { choice in
                if may(\.setHistory) {
                    RadioRow(choice.title, selected: draft.history == choice.history) { draft.history = choice.history }
                } else if settings.history == choice.history {
                    ListRow(choice.title)
                }
            }
        }
        SettingsGroup("More") {
            SwitchRow(
                may(\.setGuests) ? "Guests can join without an account" : "Guests without an account",
                on: may(\.setGuests) ? draft.guests : settings.guests,
                allowed: may(\.setGuests),
                states: ("Can join", "Can't join")
            ) { draft.guests = $0 }
            if !settings.isSpace {
                let open = may(\.setEncryption) && !settings.encrypted
                SwitchRow(
                    "End-to-end encryption",
                    on: open ? draft.encrypted : settings.encrypted,
                    detail: "It can't be turned off once it is on.",
                    allowed: open
                ) { draft.encrypted = $0 }
            }
            Version(state: state, model: model, settings: settings)
            if let space = state.rooms.view.space,
               state.rooms.channelsOf(space).contains(where: { $0.id == model.id }),
               state.mayMove(model.id, in: space) {
                ActionRow(
                    settings.isSpace ? "Delete category" : "Delete room",
                    detail: nil,
                    action: "Delete",
                    danger: true
                ) {
                    state.show(.delete(spaceId: space, id: model.id, name: settings.name, category: settings.isSpace))
                }
            }
        }
        if changed { SaveRow(onSave: { save(update) }, onReset: reset) }
    }

    @ViewBuilder private var access: some View {
        let editable = may(\.setAccess)
        let shown = editable ? draft : SettingsDraft(settings)
        ForEach(accesses, id: \.title) { choice in
            let selected = shown.access == choice.access || choice.access == .serverMembers && shown.bySpace
            if editable {
                RadioRow(choice.title, selected: selected, detail: choice.detail) { draft.access = choice.access }
            } else if selected {
                ListRow(choice.title, detail: choice.detail)
            }
        }
        if shown.bySpace {
            AllowedSpaces(
                state: state, model: model, draft: editable ? $draft : .constant(shown), editable: editable
            )
        }
    }

    @ViewBuilder private var picture: some View {
        let editable = may(\.setAvatar)
        let keep = draft.picture == .keep || !editable
        HStack(spacing: Sizes.gap) {
            Avatar(model.id, keep ? settings.avatar : nil, size: Sizes.avatarCard)
            if editable {
                KovaButton("Upload image") { picking = true }
                if settings.avatar != nil && keep {
                    KovaButton("Remove image", kind: .quiet) { draft.picture = .remove }
                }
            }
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .picturePicker($picking, toasts: state.toasts) { draft.picture = .set(value: $0) }
        if editable, case .set = draft.picture { Note("The new image shows after you save.") }
    }

    private func may(_ right: Right) -> Bool { state.may(right, in: model.id) }

    // A right can go away while something is typed. The text stays, but only allowed changes are sent.
    private var update: SettingsUpdate {
        draft.limited(to: settings, may).update(
            may(\.setName) && name != settings.name ? name.trimmed : settings.name,
            may(\.setTopic) && topic != settings.topic ? topic.trimmed : settings.topic
        )
    }

    private func save(_ update: SettingsUpdate) {
        var sent = update
        if sent.guests == settings.guests { sent.guests = nil }
        model.send(.saveSettings(roomId: model.id, update: sent))
    }

    private func reset() {
        draft = SettingsDraft(settings)
        name = settings.name
        topic = settings.topic
    }
}

private struct SaveRow: View {
    let onSave: () -> Void
    let onReset: () -> Void

    var body: some View {
        HStack(spacing: Sizes.gap) {
            Note("You have unsaved changes").frame(maxWidth: .infinity, alignment: .leading)
            KovaButton("Reset", kind: .quiet, onClick: onReset)
            KovaButton("Save changes", kind: .primary, onClick: onSave)
        }
        .padding(.vertical, Sizes.gap)
    }
}
