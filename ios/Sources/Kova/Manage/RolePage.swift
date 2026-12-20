import KovaCore
import SwiftUI

private let shownPeople = 12

struct RolePage: View {
    let state: AppState
    let model: ManageModel
    let level: Int64
    let back: () -> Void

    var body: some View {
        if let roles = model.roles {
            let title = roleOptions(roles).first { $0.level == level }?.name ?? "Level \(level)"
            let custom = roles.custom.first { $0.level == level }
            SettingsPage(title, hint: "Power level \(level)", onBack: back) {
                if let custom, state.may(\.setCustomRoles, in: model.id), level < roles.ownLevel {
                    ActionRow("Role name", detail: nil, action: "Rename") { rename(roles, custom) }
                    ActionRow("Delete role", detail: "People keep their power level.", action: "Delete", danger: true) {
                        save(roles.custom.filter { $0.level != level })
                        back()
                    }
                }
                if level != memberLevel { PeopleWith(state: state, model: model, roles: roles, level: level) }
                if let report = model.report { ReportRow(report: report) { model.report = nil } }
                SettingsGroup("Permissions") {
                    ForEach(model.spreads(), id: \.permission) { entry in
                        PermissionRow(
                            state: state, model: model, roles: roles, level: level,
                            permission: entry.permission, spread: entry.spread
                        )
                    }
                }
            }
        }
    }

    private func save(_ next: [CustomRole]) {
        model.send(.saveCustomRoles(serverId: model.id, roles: next))
    }

    private func rename(_ roles: Roles, _ custom: CustomRole) {
        state.show(.asked(AskedForm(
            title: "Rename the role",
            hint: "Everyone with this role keeps it.",
            accept: "Save name",
            inputs: [FormInput(label: "Role name", given: custom.name)],
            onAccept: { values, _ in
                guard let renamed = values.first else { return }
                save(roles.custom.map { $0.level == level ? CustomRole(name: renamed, level: $0.level) : $0 })
            }
        )))
    }
}

private struct PeopleWith: View {
    let state: AppState
    let model: ManageModel
    let roles: Roles
    let level: Int64

    var body: some View {
        let people = model.ranked.filter { $0.powerLevel == level || level == adminLevel && $0.powerLevel > level }
        SettingsGroup("People with this role") {
            if people.isEmpty {
                let gives = state.may(\.setPowerLevels, in: model.id)
                Note(gives ? "Nobody yet. Give it to someone under Members." : "Nobody yet.")
            }
            ForEach(people.prefix(shownPeople), id: \.userId) { person in
                let own = person.userId == state.rooms.view.own?.userId
                let removable = canSetLevel(roles: roles, targetLevel: person.powerLevel, ownTarget: own, newLevel: memberLevel)
                    && (!own || people.count > 1)
                ListRow(
                    state.people.name(person.userId, person.name),
                    detail: person.userId,
                    leading: { Avatar(person.userId, person.avatar, size: Sizes.avatarList) },
                    trailing: {
                        if removable {
                            KovaButton("Remove", kind: .quiet) {
                                setLevel(state, model, person.userId, memberLevel, own: own)
                            }
                        }
                    }
                )
            }
            if people.count > shownPeople { Note("\(people.count - shownPeople) more") }
        }
    }
}

@MainActor
func setLevel(_ state: AppState, _ model: ManageModel, _ userId: String, _ level: Int64, own: Bool) {
    let apply = {
        if model.space {
            let rooms = state.rooms.channelsOf(model.id).filter { state.rooms.room($0.id) != nil }.count
            askSpace(state, model, .person(userId: userId, level: level), rooms: rooms + 1)
        } else {
            model.setLevel(userId, level)
        }
    }
    if own {
        state.show(.confirm(
            title: "Lower your own role?",
            accept: "Lower",
            hint: "Only someone with a higher role can give it back to you.",
            danger: true,
            onAccept: apply
        ))
    } else {
        apply()
    }
}

@MainActor
private func askSpace(_ state: AppState, _ model: ManageModel, _ change: SpaceChange, rooms: Int) {
    model.report = nil
    state.show(.confirm(
        title: "Change this in \(rooms == 1 ? "1 room" : "\(rooms) rooms")?",
        accept: "Change",
        hint: "It applies to the space and the rooms in it. Rooms where you can't change roles are left out.",
        onAccept: { state.client.server(command: .applyToSpace(spaceId: model.id, change: change)) }
    ))
}

private struct PermissionRow: View {
    let state: AppState
    let model: ManageModel
    let roles: Roles
    let level: Int64
    let permission: Permission
    let spread: Spread

    var body: some View {
        let on = level >= spread.highest
        let next = on ? levelAbove(roles, level) : level
        let allowed = next.map { canSetPermission(roles: roles, current: spread.highest, newLevel: $0) } ?? false
        let text = permissionText(permission, space: model.space)
        SwitchRow(
            text.title,
            on: on,
            detail: spread.mixed ? "\(text.detail) Differs between rooms." : text.detail,
            allowed: allowed,
            states: ("Allowed", "Not allowed")
        ) { _ in
            guard let next else { return }
            if model.space {
                askSpace(state, model, .permission(permission: permission, level: next), rooms: model.roomsWith(permission))
            } else {
                model.send(.setPermission(roomId: model.id, permission: permission, level: next))
            }
        }
    }
}
