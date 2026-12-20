import KithCore
import SwiftUI

private let maxListed = 4
private let minuteMs: UInt64 = 60_000
private let hourMs = 60 * minuteMs
private let dayMs = 24 * hourMs
private let bannerOverlap: CGFloat = 28
private let labelWidth: CGFloat = 116
private let chipIcon: CGFloat = 16
private let aboutSeparator = " · "
private let mutualHeight: CGFloat = 220
private let tabHeight: CGFloat = 40
private let tabLine: CGFloat = 2

@MainActor
func profileBanner(state: AppState, userId: String) -> MediaRef? {
    state.people.card.flatMap { $0.userId == userId ? $0.banner : nil }
        ?? state.people.own.flatMap { $0.userId == userId ? $0.banner : nil }
}

extension AppState {
    func showPicture(_ media: MediaRef, name: String) {
        let image = CoreImage(
            media: media,
            name: name,
            width: nil,
            height: nil,
            size: nil,
            animated: false,
            blurhash: nil,
            caption: nil,
            sticker: false
        )
        show(.viewer([ViewerPage(slide: .picture(image), title: name)], at: 0, PictureSpot()))
    }
}

struct ProfileCard: View {
    let state: AppState
    let userId: String
    let name: String
    let avatar: MediaRef?
    var showsStatus = true
    var onEdit: (() -> Void)?
    var onPicture: ((MediaRef) -> Void)?

    var body: some View {
        let people = state.people
        let card = people.card.flatMap { $0.userId == userId ? $0 : nil }
        let own = people.own.flatMap { $0.userId == userId ? $0 : nil }
        let presence = people.presence[userId]
            ?? own.map { PresenceInfo(presence: $0.presence, lastActiveMs: nil, status: $0.status) }
        let banner = profileBanner(state: state, userId: userId)
        let picture = card.flatMap { $0.roomAvatar ?? $0.avatar } ?? own?.avatar ?? avatar
        VStack(alignment: .leading, spacing: Sizes.fieldPadding) {
            HStack(alignment: banner == nil ? .bottom : .top, spacing: Sizes.fieldPadding) {
                let shown = Avatar(
                    userId,
                    picture,
                    size: Sizes.avatarCard,
                    presence: presenceColor(presence?.presence),
                    around: Palette.surface
                )
                if let picture, let onPicture {
                    Button { onPicture(picture) } label: { shown }
                        .buttonStyle(.plain)
                        .accessibilityLabel("View picture")
                } else {
                    shown
                }
                if showsStatus, let status = presence?.status {
                    KithText(status)
                        .padding(.horizontal, Sizes.fieldPadding)
                        .padding(.vertical, Sizes.gap)
                        .background(Palette.selected, in: Shapes.bubble)
                        .padding(.top, banner == nil ? 0 : bannerOverlap + Sizes.gap)
                }
                if let onEdit {
                    Spacer(minLength: 0)
                    IconButton(Icons.edit, "Edit profile", onClick: onEdit)
                        .background(Palette.selected, in: Circle())
                }
            }
            .padding(.top, banner == nil ? 0 : -bannerOverlap)
            Identity(
                userId: userId,
                name: card?.name ?? own?.name ?? name,
                nickname: people.nicknames[userId],
                pronouns: card?.pronouns ?? own?.pronouns,
                presence: presence
            ) { state.copy(userId) }
            if let card { Chips(state: state, card: card) }
            if let card { Details(state: state, card: card) }
        }
        .padding(.horizontal, Sizes.gap)
    }
}

struct ProfileRow {
    let icon: Icon
    let label: String
    var danger = false
    var stays = false
    let onClick: () -> Void
}

struct ProfileSheet: View {
    let state: AppState
    let userId: String
    let name: String
    let avatar: MediaRef?
    let onClosed: () -> Void
    @State private var naming = false

    var body: some View {
        Sheet(
            title: naming ? "Nickname for \(name)" : nil,
            onBack: naming ? { naming = false } : nil,
            glow: naming ? nil : Palette.sender(userId),
            header: banner.map { AnyView(Banner(media: $0, rounded: false)) },
            onClosed: onClosed
        ) { sheet in
            if naming {
                NicknameForm(state: state, userId: userId) { sheet.close() }
            } else {
                profile(sheet)
            }
        }
    }

    private var banner: MediaRef? {
        naming ? nil : profileBanner(state: state, userId: userId)
    }

    private func profile(_ sheet: SheetScope) -> some View {
        let card = state.people.card.flatMap { $0.userId == userId ? $0 : nil }
        let own = userId == state.people.userId
        return Group {
            ProfileCard(
                state: state,
                userId: userId,
                name: name,
                avatar: avatar,
                onEdit: own ? { sheet.close { state.openSettings(.profile) } } : nil,
                onPicture: { media in sheet.close { state.showPicture(media, name: name) } }
            )
            if let card {
                Mutual(card: card) { id in sheet.close { state.openWhenJoined(id) } }
            }
            Separator().padding(.vertical, Sizes.gap)
            let rows = profileRows()
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                if index == rows.firstIndex(where: \.danger) { MenuDivider() }
                MenuRow(row.icon, row.label, danger: row.danger, opens: row.stays) {
                    if row.stays { row.onClick() } else { sheet.close(then: row.onClick) }
                }
            }
        }
    }

    private func profileRows() -> [ProfileRow] {
        let shownName = state.people.name(userId, name)
        let own = userId == state.people.userId
        let chat = state.chat
        var rows: [ProfileRow] = []
        if let open = chat, open.room.may(\.sendMessages), open.side?.conversation != nil || open.room.writable {
            rows.append(ProfileRow(icon: Icons.mention, label: "Mention") {
                let thread = open.side?.conversation
                if thread == nil { open.show(nil) }
                (thread ?? open.main).composer.mention(.user(userId: userId, name: name))
            })
        }
        if !own {
            rows.append(ProfileRow(icon: Icons.message, label: "Message") {
                state.client.changeMembership(change: .startDirect(value: userId))
            })
        }
        if own { return rows }
        let nicknamed = state.people.nicknames[userId] != nil
        rows.append(
            ProfileRow(icon: Icons.accountEdit, label: nicknamed ? "Change nickname" : "Set nickname", stays: true) {
                naming = true
            }
        )
        let ignored = state.people.ignored.contains(userId)
        rows.append(
            ProfileRow(icon: ignored ? Icons.eye : Icons.eyeOff, label: ignored ? "Stop ignoring" : "Ignore") {
                state.client.setIgnored(userId: userId, ignored: !ignored)
            }
        )
        rows.append(ProfileRow(icon: Icons.shieldLock, label: "Verify") {
            state.client.security(command: .verifyUser(value: userId))
        })
        let member = chat?.members.find(userId)
        let moderate = { (moderation: Moderation) in
            guard let chat else { return }
            state.show(
                .reason(.moderate(roomId: chat.room.id, userId: userId, name: shownName, moderation: moderation))
            )
        }
        if member?.canKick == true, chat?.room.may(\.kick) != false {
            rows.append(ProfileRow(icon: Icons.accountRemove, label: "Remove from the room", danger: true) {
                moderate(.kick)
            })
        }
        if member?.canBan == true, chat?.room.may(\.ban) != false {
            rows.append(ProfileRow(icon: Icons.ban, label: "Ban", danger: true) { moderate(.ban) })
        }
        rows.append(ProfileRow(icon: Icons.flag, label: "Report", danger: true) {
            state.show(.reason(.report(.user(value: userId), name: shownName)))
        })
        return rows
    }
}

private struct Identity: View {
    let userId: String
    let name: String
    let nickname: String?
    let pronouns: String?
    let presence: PresenceInfo?
    let onCopy: () -> Void
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Line(nickname ?? name, style: .title)
            if nickname != nil { Line(name, style: .label) }
            HStack(spacing: Sizes.gap / 2) {
                KithText(userId, style: .label, color: Palette.muted, lines: 2)
                Glyph(
                    copied ? Icons.check : Icons.copy,
                    size: chipIcon,
                    color: copied ? Palette.live : Palette.textSecondary
                )
            }
            .padding(.vertical, Sizes.gap)
            .pressable {
                onCopy()
                copied = true
            }
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isButton)
            .accessibilityHint("Copy user ID")
            .accessibilityValue(copied ? "Copied" : "")
            if !about.isEmpty { KithText(about, style: .label) }
        }
    }

    private var about: String {
        [pronouns, presence.map { presenceLabel($0) }].compactMap(\.self).joined(separator: aboutSeparator)
    }
}

private struct Chips: View {
    let state: AppState
    let card: UserCard

    var body: some View {
        let role = card.powerLevel.map { card.customRole ?? roleName($0, nil) }
        let zone = card.timeZone.flatMap(TimeZone.init(identifier:))
        if role != nil || zone != nil {
            HStack(spacing: Sizes.gap) {
                if let role { Chip(icon: Icons.shieldAccount, label: "Role", value: role) }
                if let zone {
                    Chip(
                        icon: Icons.clock,
                        label: "Local time",
                        value: Clock(zone: zone, clock24h: state.preferences.now.clock24h).time(nowMs())
                    )
                }
            }
        }
    }
}

private struct Chip: View {
    let icon: Icon
    let label: String
    let value: String

    var body: some View {
        HStack(spacing: Sizes.gap / 2) {
            Glyph(icon, size: chipIcon, label: label)
            Line(value, style: .label)
        }
        .padding(.horizontal, Sizes.gap)
        .padding(.vertical, Sizes.gap / 2)
        .background(Palette.field, in: Capsule())
        .accessibilityElement(children: .combine)
    }
}

private struct Details: View {
    let state: AppState
    let card: UserCard

    var body: some View {
        if let roomName = card.roomName {
            Detail(label: state.rooms.view.space != nil ? "Space nickname" : "Room nickname", value: roomName)
        }
        if let since = card.memberSinceMs {
            Detail(label: "Member since", value: memberSince(since))
        }
    }
}

private enum MutualKind { case rooms, spaces, direct }

private struct Mutual: View {
    let card: UserCard
    let onOpen: (String) -> Void
    @State private var open: MutualKind?

    var body: some View {
        let rooms = card.mutualRooms ?? []
        let tabs = [
            (MutualKind.rooms, "Rooms", rooms.count),
            (.spaces, "Spaces", card.mutualServers.count),
            (.direct, "DMs", card.mutualDirect.count),
        ].filter { $0.2 > 0 }
        if !tabs.isEmpty {
            VStack(alignment: .leading, spacing: Sizes.gap / 2) {
                HStack(spacing: 0) {
                    Line("In common", style: .small).padding(.trailing, Sizes.gap)
                    ForEach(tabs, id: \.1) { kind, label, count in
                        tab(kind, "\(label) \(count)")
                    }
                }
                .padding(.horizontal, Sizes.gap)
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(alignment: .bottom) { Separator() }
                switch open {
                case .rooms?:
                    list(rooms.count) {
                        ForEach(rooms, id: \.id) { room in
                            ListRow(room.name, onClick: { onOpen(room.id) }, leading: {
                                Avatar(room.id, room.avatar, size: Sizes.avatarList)
                            })
                        }
                    }
                case .spaces?: names(card.mutualServers)
                case .direct?: names(card.mutualDirect)
                case nil: EmptyView()
                }
            }
        }
    }

    private func tab(_ kind: MutualKind, _ label: String) -> some View {
        let selected = open == kind
        return Line(label, color: selected ? Palette.textBright : Palette.textSecondary)
            .padding(.horizontal, Sizes.gap)
            .frame(minHeight: tabHeight)
            .overlay(alignment: .bottom) {
                if selected { Palette.accent.frame(height: tabLine) }
            }
            .pressable { open = selected ? nil : kind }
            .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func names(_ names: [String]) -> some View {
        list(names.count) {
            ForEach(Array(names.enumerated()), id: \.offset) { _, name in ListRow(name) }
        }
    }

    @ViewBuilder
    private func list(_ count: Int, @ViewBuilder rows: () -> some View) -> some View {
        let stack = LazyVStack(spacing: 0, content: rows)
        if count > maxListed {
            ScrollView { stack }.frame(height: mutualHeight)
        } else {
            stack
        }
    }
}

private struct Detail: View {
    let label: String
    let value: String

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 0) {
            KithText(label, style: .label, color: Palette.muted).frame(width: labelWidth, alignment: .leading)
            KithText(value, style: .label, color: Palette.text)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
    }
}

private func memberSince(_ ms: UInt64) -> String {
    let format = DateFormatter()
    format.locale = Locale(identifier: "en")
    format.dateFormat = "d MMMM yyyy"
    return format.string(from: Date(timeIntervalSince1970: Double(ms) / 1000))
}

func listed(_ names: [String]) -> String? {
    guard !names.isEmpty else { return nil }
    let more = names.count - maxListed
    return names.prefix(maxListed).joined(separator: ", ") + (more > 0 ? " and \(more) more" : "")
}

func presenceLabel(_ info: PresenceInfo, nowMs now: UInt64 = nowMs()) -> String {
    switch info.presence {
    case .online: "Online"
    case .idle: "Idle"
    case .doNotDisturb: "Do not disturb"
    case .offline: info.lastActiveMs.map { "Offline, last active \(ago($0, now))" } ?? "Offline"
    }
}

func ago(_ thenMs: UInt64, _ nowMs: UInt64) -> String {
    let elapsed = nowMs > thenMs ? nowMs - thenMs : 0
    let (count, unit): (UInt64, String) =
        elapsed < minuteMs ? (0, "")
        : elapsed < hourMs ? (elapsed / minuteMs, "minute")
        : elapsed < dayMs ? (elapsed / hourMs, "hour")
        : (elapsed / dayMs, "day")
    if unit.isEmpty { return "just now" }
    return "\(count) \(unit)\(count == 1 ? "" : "s") ago"
}

private struct NicknameForm: View {
    let state: AppState
    let userId: String
    let onDone: () -> Void
    @State private var input: String

    init(state: AppState, userId: String, onDone: @escaping () -> Void) {
        self.state = state
        self.userId = userId
        self.onDone = onDone
        _input = State(initialValue: state.people.nicknames[userId] ?? "")
    }

    var body: some View {
        SheetForm(
            "Save",
            hint: "Only you see it, on all your devices.",
            onAccept: save
        ) {
            Field(text: $input, "Nickname", focused: true, onDone: save)
            if state.people.nicknames[userId] != nil {
                MenuRow(Icons.close, "Remove nickname") {
                    state.client.setNickname(userId: userId, nickname: nil)
                    onDone()
                }
            }
        }
    }

    private func save() {
        state.client.setNickname(userId: userId, nickname: input.trimmed.isEmpty ? nil : input.trimmed)
        onDone()
    }
}
