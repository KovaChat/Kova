import KovaCore
import SwiftUI

struct ChoiceToggle: View {
    let state: AppState
    let title: String
    let detail: String
    let choice: WritableKeyPath<Choices, Bool>

    init(_ state: AppState, _ title: String, _ detail: String, _ choice: WritableKeyPath<Choices, Bool>) {
        self.state = state
        self.title = title
        self.detail = detail
        self.choice = choice
    }

    var body: some View {
        SwitchRow(title, on: state.preferences.now[keyPath: choice], detail: detail) { wanted in
            state.change { $0[keyPath: choice] = wanted }
        }
    }
}

struct ProblemReportsRow: View {
    let state: AppState

    var body: some View {
        SwitchRow(
            "Send anonymous problem reports",
            on: state.preferences.now.sharesReports == true,
            detail: "Sent when Kova crashes, freezes or can't do something. They help the development of Kova by a LOT. A report has the place in the code and the model and system version of your phone, never your messages, names or account."
        ) { state.answerReports($0) }
    }
}

struct PrivacyPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        SettingsPage(
            "Privacy",
            hint: "Control what other people can see about your activity.",
            onBack: back
        ) {
            SettingsGroup("What others see") {
                ChoiceToggle(state, "Send read receipts", "Others see how far you have read.", \.readReceipts)
                ChoiceToggle(state, "Send typing notices", "Others see when you are typing.", \.typingNotices)
            }
            SettingsGroup("Ignored people") {
                let ignored = state.people.ignored.sorted()
                if ignored.isEmpty {
                    Note("You aren't ignoring anyone. Open the profile of a person to ignore them, and their messages and invites are hidden.")
                }
                ForEach(ignored, id: \.self) { userId in
                    let known = state.directory.ignored.first { $0.userId == userId }
                    ActionRow(
                        state.people.name(userId, known?.name ?? userId),
                        detail: userId,
                        action: "Stop ignoring"
                    ) { state.client.setIgnored(userId: userId, ignored: false) }
                }
            }
            SettingsGroup("Files you send") {
                ChoiceToggle(
                    state,
                    "Always remove location data",
                    "Kova removes it from pictures and videos before they are sent, with names and serial numbers. Otherwise it asks.",
                    \.alwaysRemovesLocation
                )
            }
            PreviewsGroup(state: state)
            SettingsGroup("Hide my IP address") {
                ChoiceToggle(state, "In calls", relayDetail.calls, \.hidesAddressInCalls)
                ChoiceToggle(state, "In direct files", relayDetail.files, \.hidesAddress)
            }
            SettingsGroup("Problem reports") { ProblemReportsRow(state: state) }
            SettingsGroup("Links") {
                ChoiceToggle(
                    state,
                    "Show link previews and GIFs",
                    "GIF links load from the GIF site, videos and sounds from theirs once you press play. Everything else comes from your homeserver, so the linked site never sees you.",
                    \.linkPreviews
                )
                ChoiceToggle(
                    state,
                    "Preview links in encrypted rooms",
                    "Your homeserver sees the link when it makes the preview. The rest of the message stays private.",
                    \.encryptedLinkPreviews
                )
            }
        }
        .task { state.client.transfer(command: .checkRelay) }
    }

    private var relayDetail: (calls: String, files: String) {
        switch state.settings.relay {
        case true?: (
            "Calls without a call server go through the relay of your homeserver, so the other person can't see your address. This adds delay and can make sound and video a lot worse. Your homeserver supports this.",
            "Files you send directly go through the relay of your homeserver. This is slower. Your homeserver supports this."
        )
        case false?: (
            "Your homeserver has no relay, so it does not support this. Calls without a call server fail while this is on.",
            "Your homeserver has no relay, so it does not support this. Files you send directly fail while this is on."
        )
        case nil: (
            "Calls without a call server go through a relay of your homeserver, so the other person can't see your address. This adds delay and can make sound and video a lot worse, and not every homeserver has one.",
            "Files you send directly go through a relay of your homeserver. This is slower, and not every homeserver has one."
        )
        }
    }
}

struct AppearancePage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        SettingsPage(
            "Appearance",
            hint: "Text follows the font size in the settings of your phone.",
            onBack: back
        ) {
            SettingsGroup("Messages") {
                ChoiceToggle(state, "24-hour clock", "Show times like 14:05 instead of 2:05 PM.", \.clock24h)
                ChoiceToggle(state, "Compact mode", "Less space between message groups.", \.compact)
                ChoiceToggle(state, "Show avatars", "Profile pictures next to messages.", \.showAvatars)
                ChoiceToggle(
                    state,
                    "Round profile pictures",
                    "Show people and rooms as circles instead of rounded squares.",
                    \.roundAvatars
                )
                ChoiceToggle(
                    state,
                    "Show room changes",
                    "Lines like who joined or left, and which settings of the room changed.",
                    \.showRoomChanges
                )
                ChoiceToggle(
                    state,
                    "Animate GIFs",
                    "Play GIFs in the chat. When off they show their first frame.",
                    \.animateGifs
                )
            }
            SettingsGroup("Spaces") {
                ChoiceToggle(
                    state,
                    "Show rooms you have not joined",
                    "List every room of a space, dimmed until you join it.",
                    \.showUnjoinedRooms
                )
                ChoiceToggle(
                    state,
                    "Hide muted rooms",
                    "Rooms that never notify you are not in the list.",
                    \.hideMutedRooms
                )
            }
        }
    }
}

struct CustomizationPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        SettingsPage("Customization", hint: "Fine-tune how Kova moves and sounds. Only on this phone.", onBack: back) {
            SettingsGroup("Motion") {
                ChoiceToggle(
                    state,
                    "Animations",
                    "Pictures, messages and call tiles move to their new place.",
                    \.animations
                )
            }
            SettingsGroup("Sounds") {
                ChoiceToggle(
                    state,
                    "Mute and deafen",
                    "When you mute or deafen yourself. Only you hear it.",
                    \.muteSounds
                )
            }
        }
    }
}

struct GifsPage: View {
    let state: AppState
    let back: () -> Void
    @State private var key = ""

    var body: some View {
        SettingsPage(
            "GIFs",
            hint: "Search and send GIFs from Klipy, and keep your own library.",
            onBack: back
        ) {
            GifLibraryGroup(state: state)
            TagGroup(state: state)
            SettingsGroup("Klipy") {
                ListRow("API key", detail: "Needed for Klipy search and trending. Get a free key at partner.klipy.com. It is kept in the key store of your phone.")
                Field(text: $key, "Klipy API key", onDone: save) { KovaButton("Save", onClick: save) }
                ActionRow(
                    "Remove the key",
                    detail: "Klipy search stops working until you add a key again. Your GIF library stays.",
                    action: "Remove",
                    danger: true
                ) {
                    state.client.setKlipyKey(key: nil)
                    state.toasts.info("Klipy key removed.")
                }
            }
        }
    }

    private func save() {
        if key.trimmed.isEmpty {
            state.toasts.error("Paste a Klipy API key first.")
        } else {
            state.client.setKlipyKey(key: key.trimmed)
            key = ""
            state.toasts.info("Klipy key saved.")
        }
    }
}

struct AdvancedPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        SettingsPage("Advanced", hint: "Settings you rarely need to change.", onBack: back) {
            SettingsGroup("Files") {
                KovaButton("Delete cached files", kind: .quiet) {
                    state.show(
                        .confirm(
                            title: "Delete cached files?",
                            accept: "Delete",
                            hint: "Pictures and files load again when you open them. Messages and logins stay.",
                            onAccept: { state.clearCache() }
                        )
                    )
                }
            }
        }
    }
}
