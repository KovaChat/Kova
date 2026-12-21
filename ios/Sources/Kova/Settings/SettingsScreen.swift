import KovaCore
import SwiftUI

enum SettingsSection: CaseIterable {
    case accounts, bridges, profile, account, privacy, encryption, sessions, identity, blockLists, homeserver
    case appearance, customization, notifications, voice, gifs, emoji, advanced, support, about

    var group: String {
        switch self {
        case .accounts, .bridges, .profile, .account, .privacy, .encryption, .sessions, .identity, .blockLists, .homeserver:
            "Account"
        default: "App"
        }
    }

    var label: String {
        switch self {
        case .profile: "Profile"
        case .accounts: "Accounts"
        case .bridges: "Other chat apps"
        case .account: "Login and contact"
        case .sessions: "Sessions"
        case .encryption: "Encryption"
        case .identity: "Being found"
        case .blockLists: "Block lists"
        case .homeserver: "Homeserver"
        case .privacy: "Privacy"
        case .appearance: "Appearance"
        case .customization: "Customization"
        case .voice: "Voice and video"
        case .notifications: "Notifications"
        case .emoji: "Emoji"
        case .gifs: "GIFs"
        case .advanced: "Advanced"
        case .support: "Support Kova"
        case .about: "About"
        }
    }

    var icon: Icon {
        switch self {
        case .profile: Icons.account
        case .accounts: Icons.members
        case .bridges: Icons.message
        case .account: Icons.email
        case .sessions: Icons.device
        case .encryption: Icons.shieldLock
        case .identity: Icons.search
        case .blockLists: Icons.ban
        case .homeserver: Icons.compass
        case .privacy: Icons.eyeOff
        case .appearance: Icons.image
        case .customization: Icons.edit
        case .voice: Icons.microphone
        case .notifications: Icons.bellOutline
        case .emoji: Icons.emoji
        case .gifs: Icons.star
        case .advanced: Icons.settings
        case .support: Icons.heart
        case .about: Icons.source
        }
    }
}

struct SettingsScreen: View {
    let state: AppState
    let onBack: () -> Void
    @State private var last = SettingsSection.accounts

    var body: some View {
        let model = state.settings
        let section = model.section
        let shown = section ?? last
        Panes(open: section != nil, onClose: { model.section = nil }) {
            SectionList(state: state, onBack: onBack) { model.section = $0 }
        } empty: {
            SectionPage(state: state, section: shown, back: onBack)
        } above: {
            SectionPage(state: state, section: shown) { model.section = nil }
        }
        .onChange(of: section, initial: true) { _, now in if let now { last = now } }
        .task {
            let client = state.client
            client.profile(command: .loadOwn)
            client.account(command: .load)
            client.security(command: .loadDevices)
            client.identity(command: .load)
            client.explore(command: .loadIgnored)
            client.loadStorageProtection()
        }
    }
}

private struct SectionPage: View {
    let state: AppState
    let section: SettingsSection
    let back: () -> Void

    var body: some View {
        switch section {
        case .profile: ProfilePage(state: state, back: back)
        case .accounts: AccountsPage(state: state, back: back)
        case .bridges: BridgesPage(state: state, back: back)
        case .account: AccountPage(state: state, back: back)
        case .sessions: SessionsPage(state: state, back: back)
        case .encryption: EncryptionPage(state: state, back: back)
        case .identity: IdentityPage(state: state, back: back)
        case .blockLists: BlockListsPage(state: state, back: back)
        case .homeserver: HomeserverPage(state: state, back: back)
        case .privacy: PrivacyPage(state: state, back: back)
        case .appearance: AppearancePage(state: state, back: back)
        case .customization: CustomizationPage(state: state, back: back)
        case .voice: VoicePage(state: state, back: back)
        case .notifications: NotificationsPage(state: state, back: back)
        case .emoji: PacksPage(state: state, roomId: nil, onBack: back)
        case .gifs: GifsPage(state: state, back: back)
        case .advanced: AdvancedPage(state: state, back: back)
        case .support: SupportPage(state: state, back: back)
        case .about: AboutPage(state: state, back: back)
        }
    }
}

private struct SectionList: View {
    let state: AppState
    let onBack: () -> Void
    let onOpen: (SettingsSection) -> Void

    private var groups: [(String, [SettingsSection])] {
        var found: [(String, [SettingsSection])] = []
        for section in SettingsSection.allCases where section != .homeserver || state.settings.administers {
            if let last = found.indices.last, found[last].0 == section.group {
                found[last].1.append(section)
            } else {
                found.append((section.group, [section]))
            }
        }
        return found
    }

    var body: some View {
        let name = state.rooms.view.own?.name ?? state.people.userId
        VStack(spacing: 0) {
            Header("Settings", background: Palette.surface, back: onBack)
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if let own = state.rooms.view.own { ownRow(own) }
                    ForEach(groups, id: \.0) { group, sections in
                        SectionLabel(group)
                        ForEach(sections, id: \.self) { section in
                            MenuRow(section.icon, section.label, opens: true) { onOpen(section) }
                        }
                    }
                    MenuRow(Icons.logOut, "Log out of \(name)", danger: true) {
                        state.show(
                            .confirm(
                                title: "Log out of \(name)?",
                                accept: "Log out",
                                hint: "Set up recovery first if you have not, or you may lose access to your encrypted messages on this device.",
                                danger: true,
                                onAccept: { state.client.logout() }
                            )
                        )
                    }
                    .padding(.top, Sizes.gap)
                }
                .padding(Sizes.gap)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Palette.surface.ignoresSafeArea())
    }

    private func ownRow(_ own: OwnPerson) -> some View {
        ListRow(
            own.name,
            detail: "\(own.userId)\n\(ownStatus(own))",
            onClick: { state.show(.status) },
            leading: {
            Avatar(
                own.userId,
                own.avatar,
                size: Sizes.avatarRail,
                presence: presenceColor(own.presence),
                around: Palette.surface
            )
            },
            trailing: { Glyph(Icons.edit, label: "Change your status, profile or account") }
        )
    }
}
