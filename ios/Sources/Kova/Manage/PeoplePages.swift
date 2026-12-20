import KovaCore
import SwiftUI

private let searchDelay = Duration.milliseconds(200)

struct MembersPage: View {
    let state: AppState
    let model: ManageModel
    let back: () -> Void
    @State private var input = ""
    @State private var chosen: Member?

    var body: some View {
        let members = model.members
        let query = input.trimmingCharacters(in: .whitespacesAndNewlines)
        let ranked = model.ranked.sorted { $0.powerLevel > $1.powerLevel }.matching(state, query)
        ListPane(
            "Members",
            detail: "\(ranked.count + members.others) people",
            onBack: back,
            actions: { InviteButton(state: state, model: model) },
            top: { SearchField(input: $input) }
        ) {
            if let report = model.report { ReportRow(report: report) { model.report = nil } }
            ForEach(ranked, id: \.userId) { person in
                let member = asMember(person)
                PersonRow(state: state, model: model, member: member) { chosen = member }
            }
            ForEach(0..<members.others, id: \.self) { position in
                let member = members.pages[position / memberPage].flatMap { page in
                    page.indices.contains(position % memberPage) ? page[position % memberPage] : nil
                }
                Group {
                    if let member {
                        if !ranked.contains(where: { $0.userId == member.userId }) {
                            PersonRow(state: state, model: model, member: member) { chosen = member }
                        }
                    } else {
                        ListRow("", leading: { Avatar("", nil, size: Sizes.avatarTimeline) })
                    }
                }
                .onAppear { members.show(position) }
            }
        }
        .task(id: query) {
            if !query.isEmpty { try? await Task.sleep(for: searchDelay) }
            guard !Task.isCancelled else { return }
            members.search(query, state.people.nicknames)
            members.show(0)
        }
        if let chosen { PersonSheet(state: state, model: model, member: chosen) { self.chosen = nil } }
    }

    private func asMember(_ person: ServerMember) -> Member {
        Member(
            userId: person.userId, name: person.name, avatar: person.avatar,
            powerLevel: person.powerLevel, canKick: false, canBan: false
        )
    }
}

struct SearchField: View {
    @Binding var input: String

    var body: some View {
        Field(text: $input, "Search by name or user ID", keyboard: .search, icon: Icons.search)
            .padding(Sizes.fieldPadding)
    }
}

struct InviteButton: View {
    let state: AppState
    let model: ManageModel

    var body: some View {
        if state.may(\.invite, in: model.id) {
            IconButton(Icons.accountPlus, "Invite people") {
                state.page = .invite(id: model.id, back: state.page)
            }
        }
    }
}

private struct PersonRow: View {
    let state: AppState
    let model: ManageModel
    let member: Member
    let onClick: () -> Void

    var body: some View {
        ListRow(
            state.people.name(member.userId, member.name),
            detail: member.userId,
            detailLines: 1,
            onClick: onClick,
            leading: { Avatar(member.userId, member.avatar, size: Sizes.avatarTimeline) },
            trailing: {
                if member.powerLevel != memberLevel {
                    Line(roleName(member.powerLevel, model.roles), style: .label, color: Palette.muted)
                }
            }
        )
    }
}

private struct PersonSheet: View {
    let state: AppState
    let model: ManageModel
    let member: Member
    let onClosed: () -> Void

    var body: some View {
        let own = member.userId == state.rooms.view.own?.userId
        let name = state.people.name(member.userId, member.name)
        let level = member.powerLevel
        Sheet(title: name, onClosed: onClosed) { sheet in
            MenuRow(Icons.account, "Profile") {
                sheet.close {
                    state.show(.profile(userId: member.userId, name: member.name, avatar: member.avatar))
                }
            }
            if let roles = model.roles {
                SectionLabel("Role")
                let isCurrent = { (option: Int64) in option == level || option == adminLevel && level > adminLevel }
                let others = roleOptions(roles).filter {
                    !isCurrent($0.level)
                        && canSetLevel(roles: roles, targetLevel: level, ownTarget: own, newLevel: $0.level)
                }
                if others.isEmpty {
                    ListRow(roleName(level, roles))
                } else {
                    ForEach(roleOptions(roles), id: \.level) { option in
                        if isCurrent(option.level) {
                            RadioRow(option.name, selected: true) { sheet.close() }
                        } else if others.contains(where: { $0.level == option.level }) {
                            RadioRow(option.name, selected: false) {
                                sheet.close { setLevel(state, model, member.userId, option.level, own: own) }
                            }
                        }
                    }
                }
                if !own && canKick(roles: roles, targetLevel: level) {
                    MenuRow(Icons.accountRemove, "Remove", danger: true) {
                        sheet.close { moderate(name, .kick) }
                    }
                }
                if !own && canBan(roles: roles, targetLevel: level) {
                    MenuRow(Icons.ban, "Ban", danger: true) { sheet.close { moderate(name, .ban) } }
                }
            }
        }
    }

    private func moderate(_ name: String, _ moderation: Moderation) {
        state.show(.reason(.moderate(roomId: model.id, userId: member.userId, name: name, moderation: moderation)))
    }
}

struct WaitingRow<Trailing: View>: View {
    let state: AppState
    let person: ServerMember
    let detail: String
    @ViewBuilder let trailing: () -> Trailing

    var body: some View {
        ListRow(
            state.people.name(person.userId, person.name),
            detail: detail,
            leading: { Avatar(person.userId, person.avatar, size: Sizes.avatarTimeline) },
            trailing: trailing
        )
    }
}

extension Array where Element == ServerMember {
    @MainActor
    func matching(_ state: AppState, _ query: String) -> [ServerMember] {
        guard !query.isEmpty else { return self }
        return filter {
            state.people.name($0.userId, $0.name).localizedCaseInsensitiveContains(query)
                || $0.userId.localizedCaseInsensitiveContains(query)
        }
    }
}
