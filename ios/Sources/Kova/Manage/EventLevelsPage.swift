import KovaCore
import SwiftUI

struct EventLevelsPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void

    var body: some View {
        SettingsPage(
            "Advanced permissions",
            hint: "The level a person needs to send each kind of event. The switches of the roles cover the usual ones, so change these only when you know what they do.",
            onBack: back
        ) {
            if let levels = model.levels {
                let editable = state.may(\.setPowerLevels, in: model.id)
                SettingsGroup("Everything else") {
                    row("Messages of any other type", .messages, levels.messages, editable)
                    row("Settings of any other type", .state, levels.state, editable)
                    row("New members start with", .members, levels.members, editable)
                }
                SettingsGroup("Single event types") {
                    ForEach(levels.events, id: \.event) { entry in
                        let slot = LevelSlot.event(value: entry.event)
                        let title = eventTitle(entry.event)
                        LevelRow(
                            title: title ?? entry.event,
                            level: entry.level,
                            editable: editable,
                            detail: title == nil ? nil : entry.event,
                            onReset: { model.send(.setEventLevel(roomId: model.id, slot: slot, level: nil)) },
                            onEdit: { edit(title ?? entry.event, slot, entry.level) }
                        )
                    }
                    if editable {
                        KovaButton("Add an event type") { addType() }
                    }
                }
            } else {
                Note("Loading the levels.")
            }
        }
    }

    private func row(_ title: String, _ slot: LevelSlot, _ level: Int64, _ editable: Bool) -> some View {
        LevelRow(title: title, level: level, editable: editable) { edit(title, slot, level) }
    }

    private func edit(_ title: String, _ slot: LevelSlot, _ level: Int64) {
        state.show(.asked(AskedForm(
            title: title,
            hint: "A whole number. Members have 0, moderators 50, admins 100.",
            accept: "Save",
            inputs: [FormInput(label: "Level", given: "\(level)")],
            onAccept: { values, _ in setEventLevel(slot, values.first ?? "") }
        )))
    }

    private func addType() {
        state.show(.asked(AskedForm(
            title: "Add an event type",
            hint: "People below the level can't send it.",
            accept: "Add",
            inputs: [FormInput(label: "Event type, like m.room.topic"), FormInput(label: "Level")],
            onAccept: { values, _ in
                guard values.count == 2 else { return }
                setEventLevel(.event(value: values[0]), values[1])
            }
        )))
    }

    private func setEventLevel(_ slot: LevelSlot, _ typed: String) {
        guard let level = Int64(typed) else {
            state.toasts.error("The level must be a whole number.")
            return
        }
        model.send(.setEventLevel(roomId: model.id, slot: slot, level: level))
    }
}

private struct LevelRow: View {
    let title: String
    let level: Int64
    let editable: Bool
    var detail: String?
    var onReset: (() -> Void)?
    let onEdit: () -> Void

    var body: some View {
        ListRow(title, detail: detail, trailing: {
            if let onReset, editable { IconButton(Icons.close, "Use the default", onClick: onReset) }
            if editable {
                KovaButton("\(level)", onClick: onEdit)
            } else {
                Line("\(level)", style: .label, color: Palette.muted)
            }
        })
    }
}
