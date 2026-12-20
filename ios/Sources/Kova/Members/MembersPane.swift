import KovaCore
import SwiftUI

private let awayOpacity = 0.5
private let searchDelay = Duration.milliseconds(150)

struct MembersPane: View {
    let state: AppState
    let chat: ChatModel
    @State private var search = ""

    private var model: MembersModel { chat.members }

    var body: some View {
        let people = state.people
        let listed = model.listing?.members ?? []
        let rows = memberRows(
            listed,
            presence: people.presence,
            nicknames: people.nicknames,
            query: search,
            roleName: model.roleName
        )
        let total = Int(clamping: model.listing?.total ?? 0)
        VStack(spacing: 0) {
            Header(
                "Members",
                detail: total == 1 ? "1 person" : "\(total.formatted()) people",
                background: Palette.surface,
                back: { chat.closeSide() },
                actions: {
                    if chat.room.may(\.invite) {
                        IconButton(Icons.accountPlus, "Invite people") { state.page = .invite(id: chat.room.id) }
                    }
                }
            )
            Field(text: $search, "Find a member", keyboard: .search, icon: Icons.search)
                .padding(Sizes.fieldPadding)
            if rows.isEmpty && model.others == 0 && model.listing != nil {
                Note("Nobody here matches.")
            }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(rows, id: \.key) { row in
                        switch row {
                        case .group(let title, let count): SectionLabel("\(title) \(count)")
                        case .person(let member, let name):
                            PersonRow(state: state, member: member, name: name)
                        }
                    }
                    if model.large && model.others > 0 {
                        SectionLabel("Member \(model.others.formatted())")
                        ForEach(0..<model.others, id: \.self) { position in
                            OtherRow(state: state, model: model, position: position)
                        }
                    }
                }
                .padding(.horizontal, Sizes.gap)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Palette.surface.ignoresSafeArea())
        .task(id: search) {
            try? await Task.sleep(for: searchDelay)
            if !Task.isCancelled { model.search(search, people.nicknames) }
        }
        .task { model.open(state.rooms.view.space) }
        .onChange(of: shown(listed), initial: true) { _, now in people.watch("members", now) }
        .onDisappear { people.watch("members", []) }
    }

    private func shown(_ listed: [Member]) -> Set<String> {
        Set((listed + model.pages.values.flatMap(\.self)).map(\.userId))
    }
}

private struct OtherRow: View {
    let state: AppState
    let model: MembersModel
    let position: Int

    var body: some View {
        let page = position / memberPage
        let found = model.pages[page]
        let index = position % memberPage
        if let found, index < found.count {
            let member = found[index]
            PersonRow(state: state, member: member, name: state.people.name(member.userId, member.name))
        } else {
            ListRow("", leading: {
                Shapes.small.fill(Palette.field)
                    .frame(width: Sizes.avatarTimeline, height: Sizes.avatarTimeline)
            })
            .accessibilityLabel("Loading")
            .task(id: "\(page) \(model.pages.count)") { model.show(position) }
        }
    }
}

private struct PersonRow: View {
    let state: AppState
    let member: Member
    let name: String

    var body: some View {
        let info = state.people.presence[member.userId]
        let online = isOnline(info)
        ListRow(
            name,
            detail: online ? info?.status : nil,
            color: online ? Palette.sender(member.userId) : Palette.dim,
            onClick: { state.openProfile(member.userId, member.name, member.avatar) },
            leading: {
                Avatar(
                    member.userId,
                    member.avatar,
                    size: Sizes.avatarTimeline,
                    presence: presenceColor(info?.presence),
                    around: Palette.surface
                )
                .opacity(online ? 1 : awayOpacity)
            }
        )
    }
}
