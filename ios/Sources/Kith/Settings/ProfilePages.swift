import KithCore
import SwiftUI

private let presences: [(Presence, String)] = [
    (.online, "Online"),
    (.idle, "Idle"),
    (.doNotDisturb, "Do not disturb"),
    (.offline, "Invisible"),
]

private func meaning(_ presence: Presence) -> String? {
    switch presence {
    case .online: nil
    case .idle: "After 10 min"
    case .doNotDisturb: "Mutes alerts"
    case .offline: "Appear offline"
    }
}

private let pictureSize: CGFloat = 88
private let bannerOverlap: CGFloat = 40
private let bannerRatio: CGFloat = 3

private struct Picked: Identifiable {
    let slot: KithCore.PictureSlot
    let path: String
    var id: String { path }
}

private enum Editing { case name, pronouns, status }

struct ProfilePage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        SettingsPage(
            "Profile",
            hint: "How other people see you. Your name and picture are public on your homeserver.",
            onBack: back
        ) {
            if let own = state.people.own {
                ProfileForm(state: state, own: own, support: state.people.support)
            } else {
                Note("Loading your profile.")
            }
        }
    }
}

private struct ProfileForm: View {
    let state: AppState
    let own: OwnProfile
    let support: ProfileSupport?
    @State private var name: String
    @State private var pronouns: String
    @State private var status: String
    @State private var zone: String
    @State private var showsTime: Bool
    @State private var picking = false
    @State private var pickingBanner = false
    @State private var cropping: Picked?
    @State private var editing: Editing?

    init(state: AppState, own: OwnProfile, support: ProfileSupport?) {
        self.state = state
        self.own = own
        self.support = support
        _name = State(initialValue: own.name ?? "")
        _pronouns = State(initialValue: own.pronouns ?? "")
        _status = State(initialValue: own.status ?? "")
        _zone = State(initialValue: own.timeZone ?? TimeZone.current.identifier)
        _showsTime = State(initialValue: own.timeZone != nil)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Sizes.padding) {
            card
            if support?.presence == true {
                Separator()
                presenceChoices
            }
            if support?.timeZone == true {
                Separator()
                time
            }
            if !changes.isEmpty {
                Separator()
                footer
            }
        }
        .onChange(of: own.name) { old, now in if name.trimmed == old ?? "" { name = now ?? "" } }
        .onChange(of: own.pronouns) { old, now in if pronouns.trimmed == old ?? "" { pronouns = now ?? "" } }
        .onChange(of: own.status) { old, now in if status.trimmed == old ?? "" { status = now ?? "" } }
        .onChange(of: own.timeZone) { old, now in
            guard showsTime == (old != nil), old == nil || zone.trimmed == old else { return }
            showsTime = now != nil
            if let now { zone = now }
        }
        .picturePicker($picking, toasts: state.toasts) { cropping = Picked(slot: .avatar, path: $0) }
        .fullScreenCover(item: $cropping) { picked in
            Cropper(slot: picked.slot, path: picked.path) { crop in
                cropping = nil
                if let crop {
                    send(.setCropped(slot: picked.slot, path: picked.path, crop: crop))
                }
            } onFailed: {
                cropping = nil
                state.toasts.error("Couldn't read that picture.")
            }
        }
    }

    private var card: some View {
        VStack(spacing: 0) {
            banner
            details
        }
        .background(Palette.surface)
        .clipShape(Shapes.panel)
    }

    private var details: some View {
        VStack(alignment: .leading, spacing: Sizes.gap / 2) {
            HStack(alignment: .top, spacing: Sizes.gap) {
                picture
                if support?.presence == true {
                    editable(.status, $status, "What are you up to?", style: .body)
                        .padding(.horizontal, Sizes.gap)
                        .padding(.vertical, Sizes.gap / 2)
                        .background(Palette.field, in: Shapes.bubble)
                        .padding(.top, bannerOverlap + Sizes.gap)
                }
            }
            if support?.displayName == false {
                KithText(own.name ?? own.userId, style: .title)
            } else {
                editable(.name, $name, "Display name", style: .title)
            }
            if support?.pronouns == true {
                editable(.pronouns, $pronouns, "Pronouns, like they/them", style: .label)
            }
            KithText(own.userId, style: .label, color: Palette.muted).textSelection(.enabled)
        }
        .padding(.horizontal, Sizes.padding)
        .padding(.top, -bannerOverlap)
        .padding(.bottom, Sizes.padding)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder
    private func editable(_ which: Editing, _ text: Binding<String>, _ placeholder: String, style: TypeStyle) -> some View {
        if editing == which {
            Field(text: text, placeholder, focused: true, onDone: { editing = nil })
        } else {
            let value = text.wrappedValue.trimmed
            Button { editing = which } label: {
                KithText(value.isEmpty ? placeholder : value, style: style, color: value.isEmpty ? Palette.muted : nil)
            }
            .buttonStyle(.plain)
            .accessibilityHint("Edit")
        }
    }

    private var picture: some View {
        let picture = Avatar(own.userId, own.avatar, size: pictureSize, around: Palette.surface)
        return Group {
            if support?.avatar == false {
                picture
            } else {
                Button { picking = true } label: { picture }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Change picture")
                    .overlay(alignment: .topTrailing) {
                        if own.avatar != nil {
                            removeBadge("Remove picture") { send(.setAvatar(value: .remove)) }
                        }
                    }
            }
        }
    }

    private func removeBadge(_ label: String, onClick: @escaping () -> Void) -> some View {
        IconButton(Icons.delete, label, onClick: onClick)
            .background(Palette.selected, in: Circle())
    }

    private var banner: some View {
        Palette.sender(own.userId)
            .aspectRatio(bannerRatio, contentMode: .fit)
            .overlay {
                if let banner = own.banner { Banner(media: banner, rounded: false) }
            }
            .overlay {
                if support?.banner == true {
                    Button { pickingBanner = true } label: { Color.clear.contentShape(Rectangle()) }
                        .buttonStyle(.plain)
                        .accessibilityLabel(own.banner == nil ? "Add banner" : "Change banner")
                }
            }
            .overlay(alignment: .topTrailing) {
                if support?.banner == true, own.banner != nil {
                    removeBadge("Remove banner") { send(.setBanner(value: nil)) }
                        .padding(Sizes.gap)
                }
            }
            .picturePicker($pickingBanner, toasts: state.toasts) { cropping = Picked(slot: .banner, path: $0) }
    }

    private var presenceChoices: some View {
        VStack(alignment: .leading, spacing: 0) {
            SectionLabel("Status")
            ForEach(presences, id: \.1) { choice, label in
                RadioRow(label, selected: own.presence == choice, detail: meaning(choice)) {
                    send(.setPresence(presence: choice, status: own.status))
                }
            }
        }
    }

    private var time: some View {
        VStack(alignment: .leading, spacing: Sizes.gap) {
            SwitchRow("Show my local time", on: showsTime, detail: "People see what time it is for you.") {
                showsTime = $0
            }
            if showsTime { Field(text: $zone, "Europe/Rome", keyboard: .url) }
        }
    }

    private var footer: some View {
        HStack(spacing: Sizes.gap) {
            KithButton("Reset", kind: .quiet, onClick: reset)
            KithButton("Save", kind: .primary, wide: true, onClick: save)
        }
    }

    private var changes: [ProfileCommand] {
        func given(_ text: String) -> String? { text.trimmed.isEmpty ? nil : text.trimmed }
        var found: [ProfileCommand] = []
        if name.trimmed != own.name ?? "" { found.append(.setName(value: name.trimmed)) }
        if given(pronouns) != own.pronouns { found.append(.setPronouns(value: given(pronouns))) }
        let shown = showsTime ? given(zone) : nil
        if shown != own.timeZone { found.append(.setTimeZone(value: shown)) }
        if given(status) != own.status {
            found.append(.setPresence(presence: own.presence, status: given(status)))
        }
        return found
    }

    private func save() {
        if showsTime, TimeZone(identifier: zone.trimmed) == nil {
            state.toasts.error("That time zone isn't known. Use a name like Europe/Rome.")
            return
        }
        UIApplication.shared.hideKeyboard()
        changes.forEach(send)
    }

    private func reset() {
        name = own.name ?? ""
        pronouns = own.pronouns ?? ""
        status = own.status ?? ""
        zone = own.timeZone ?? TimeZone.current.identifier
        showsTime = own.timeZone != nil
    }

    private func send(_ command: ProfileCommand) { state.client.profile(command: command) }
}

struct StatusSheet: View {
    let state: AppState
    let onClosed: () -> Void

    var body: some View {
        if let own = state.rooms.view.own {
            Sheet(
                glow: Palette.sender(own.userId),
                header: profileBanner(state: state, userId: own.userId).map {
                    AnyView(Banner(media: $0, rounded: false))
                },
                onClosed: onClosed
            ) { sheet in
                ProfileCard(
                    state: state,
                    userId: own.userId,
                    name: own.name,
                    avatar: own.avatar,
                    showsStatus: false,
                    onEdit: { sheet.close { state.openSettings(.profile) } },
                    onPicture: { media in sheet.close { state.showPicture(media, name: own.name) } }
                )
                StatusForm(state: state, own: own) { sheet.close() }
                MenuDivider()
                let others = state.settings.accounts.filter { $0.id != state.settings.active }
                if !others.isEmpty { SectionLabel("Switch account") }
                ForEach(others, id: \.id) { account in
                    ListRow(account.name ?? account.userId, detail: account.userId, onClick: {
                        sheet.close { state.switchAccount(account.id) }
                    }, leading: {
                        Avatar(account.userId, account.avatar, size: Sizes.avatarList)
                    })
                }
                MenuRow(Icons.add, "Add account") { sheet.close { state.addAccount() } }
            }
        }
    }
}

private struct StatusForm: View {
    let state: AppState
    let own: OwnPerson
    let onDone: () -> Void
    @State private var status: String
    @State private var presence: Presence

    init(state: AppState, own: OwnPerson, onDone: @escaping () -> Void) {
        self.state = state
        self.own = own
        self.onDone = onDone
        _status = State(initialValue: own.status ?? "")
        _presence = State(initialValue: own.presence)
    }

    var body: some View {
        SheetForm(
            "Save",
            onAccept: {
                let text = status.trimmed
                state.client.profile(
                    command: .setPresence(presence: presence, status: text.isEmpty ? nil : text)
                )
                onDone()
            }
        ) {
            Field(text: $status, "Set a status", trailing: {
                if !status.isEmpty {
                    IconButton(Icons.close, "Clear") { status = "" }
                }
            })
            ForEach(presences, id: \.1) { choice, label in
                RadioRow(label, selected: presence == choice, detail: meaning(choice)) { presence = choice }
            }
        }
    }
}
