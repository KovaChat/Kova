import KovaCore
import SwiftUI

private let levelHint =
    "A role can do everything that needs its power level or less. Moderators have 50, admins 100."

private enum Shown: Equatable {
    case role(Int64)
    case new
    case events
}

struct RolesPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void
    @State private var shown: Shown?
    @State private var last = Shown.new

    var body: some View {
        let page = shown ?? last
        SlidingPane(open: shown != nil, onClose: { shown = nil }) {
            RoleList(state: state, model: model, back: back) { shown = $0 }
        } above: {
            switch page {
            case .role(let level):
                RolePage(state: state, model: model, level: level) { shown = nil }.id(level)
            case .new: NewRole(model: model) { shown = nil }
            case .events: EventLevelsPage(state: state, model: model) { shown = nil }
            }
        }
        .onChange(of: shown) { _, now in if let now { last = now } }
    }
}

private struct RoleList: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void
    let onOpen: (Shown) -> Void

    var body: some View {
        SettingsPage(
            "Roles",
            hint: "Roles set what people can do in this \(model.space ? "space" : "room"). They map to Matrix power levels.",
            onBack: back
        ) {
            if let roles = model.roles {
                if let settings = model.settings { Repairs(state: state, model: model, settings: settings) }
                if let report = model.report { ReportRow(report: report) { model.report = nil } }
                ForEach(roleOptions(roles), id: \.level) { option in
                    ListRow(
                        option.name,
                        detail: "Power level \(option.level)",
                        onClick: { onOpen(.role(option.level)) },
                        trailing: { Line("\(count(option.level))", style: .label, color: Palette.muted) }
                    )
                }
                if state.may(\.setCustomRoles, in: model.id) {
                    KovaButton("Create role") { onOpen(.new) }.padding(.vertical, Sizes.gap)
                }
                SettingsGroup("Advanced") {
                    ListRow(
                        "Advanced permissions",
                        detail: "The level each kind of event needs.",
                        onClick: {
                            model.loadLevels()
                            onOpen(.events)
                        }
                    )
                }
            } else {
                Note("Loading the roles.")
            }
        }
    }

    private func count(_ level: Int64) -> Int {
        if level == memberLevel { return model.plain }
        return model.ranked.filter { $0.powerLevel == level || level == adminLevel && $0.powerLevel > level }.count
    }
}

struct ReportRow: View {
    let report: SpaceReport
    let onClose: () -> Void

    var body: some View {
        let changed = Int(report.changed)
        let left = report.leftOut.count
        let place = changed == 1 ? "1 room" : "\(changed) rooms"
        let summary = if changed == 0 && left == 0 {
            "Nothing had to change."
        } else if left == 0 {
            "Changed in \(place)."
        } else {
            "Changed in \(place), \(left) left out."
        }
        let details = report.leftOut.map { "\($0.name): \(reason($0.reason))" }.joined(separator: "\n")
        ActionRow(summary, detail: details.isEmpty ? nil : details, action: "Close", onClick: onClose)
    }

    private func reason(_ why: LeftOutReason) -> String {
        switch why {
        case .noPermission: "you can't change roles there"
        case .levelAboveYours: "it needs a higher role than yours"
        case .targetOutranksYou: "they have the same role as you or higher"
        case .yourOwnLevel: "your own role is never changed this way"
        case .alsoInSpace(let space): "it is also part of \(space)"
        case .failed(let problem): problem.message
        }
    }
}

private struct NewRole: View {
    let model: ManageModel
    let back: () -> Void
    @State private var name = ""
    @State private var level = ""

    var body: some View {
        let custom = model.roles?.custom ?? []
        let typedName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let typedLevel = level.trimmingCharacters(in: .whitespacesAndNewlines)
        let problem = roleProblem(typedName, typedLevel, custom)
        SettingsPage("Create role", hint: levelHint, onBack: back) {
            SettingsGroup("Role name") { Field(text: $name, "Role name") }
            SettingsGroup("Power level") { Field(text: $level, "1 to 99", keyboard: .number) }
            if !typedName.isEmpty && !typedLevel.isEmpty, let problem {
                Note(problem, color: Palette.error)
            }
            KovaButton("Create role", kind: .primary, enabled: problem == nil) {
                guard let wanted = Int64(typedLevel) else { return }
                model.send(.saveCustomRoles(serverId: model.id, roles: custom + [CustomRole(name: typedName, level: wanted)]))
                back()
            }
            .padding(.top, Sizes.padding)
        }
    }
}
