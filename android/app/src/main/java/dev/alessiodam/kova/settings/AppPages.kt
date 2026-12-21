package dev.alessiodam.kova.settings

import android.provider.Settings
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import dev.alessiodam.kova.core.TransferCommand
import dev.alessiodam.kova.picker.TagGroup
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Choices
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SwitchRow

@Composable
fun Toggle(
    state: AppState,
    title: String,
    detail: String,
    on: (Choices) -> Boolean,
    set: (Choices, Boolean) -> Choices,
) = SwitchRow(
    title,
    on(state.preferences.now),
    { wanted -> state.change { set(it, wanted) } },
    detail = detail,
)

private fun callsDetail(offered: Boolean?) = when (offered) {
    true -> "Calls without a call server go through the relay of your homeserver, so the other person can't see your address. This adds delay and can make sound and video a lot worse. Your homeserver supports this."
    false -> "Your homeserver has no relay, so it does not support this. Calls without a call server fail while this is on."
    null -> "Calls without a call server go through a relay of your homeserver, so the other person can't see your address. This adds delay and can make sound and video a lot worse, and not every homeserver has one."
}

private fun filesDetail(offered: Boolean?) = when (offered) {
    true -> "Files you send directly go through the relay of your homeserver. This is slower. Your homeserver supports this."
    false -> "Your homeserver has no relay, so it does not support this. Files you send directly fail while this is on."
    null -> "Files you send directly go through a relay of your homeserver. This is slower, and not every homeserver has one."
}

@Composable
fun ProblemReportsRow(state: AppState) = SwitchRow(
    "Send anonymous problem reports",
    state.preferences.crashReports == true,
    { share ->
        state.preferences.shareCrashReports(share)
        state.applyCrashReports()
    },
    detail = "Sent when Kova crashes, freezes or can't do something. They help the development of Kova by a LOT. A report has the place in the code and details of your system, like its version and the model of your phone, never your messages, names or account.",
)

@Composable
fun PrivacyPage(state: AppState, back: () -> Unit) = SettingsPage(
    "Privacy",
    "Control what other people can see about your activity.",
    back,
) {
    LaunchedEffect(Unit) { state.client.transfer(TransferCommand.CheckRelay) }
    Group("What others see") {
        Toggle(
            state,
            "Send read receipts",
            "Others see how far you have read.",
            { it.readReceipts },
            { now, on -> now.copy(readReceipts = on) },
        )
        Toggle(
            state,
            "Send typing notices",
            "Others see when you are typing.",
            { it.typingNotices },
            { now, on -> now.copy(typingNotices = on) },
        )
    }
    Group("Ignored people") {
        val ignored = state.people.ignored
        if (ignored.isEmpty()) {
            Note("You aren't ignoring anyone. Open the profile of a person to ignore them, and their messages and invites are hidden.")
        }
        ignored.forEach { userId ->
            val known = state.directory.ignored.firstOrNull { it.userId == userId }
            ActionRow(
                state.people.name(userId, known?.name ?: userId),
                userId,
                "Stop ignoring",
                { state.client.setIgnored(userId, false) },
            )
        }
    }
    Group("Files you send") {
        Toggle(
            state,
            "Always remove location data",
            "Kova removes it from pictures and videos before they are sent, with names and serial numbers. Otherwise it asks.",
            { it.alwaysRemovesLocation },
            { now, on -> now.copy(alwaysRemovesLocation = on) },
        )
    }
    Group("Pictures and videos") { MediaPreviewRows(state) }
    Group("Hide my IP address") {
        Toggle(
            state,
            "In calls",
            callsDetail(state.settings.hasRelay),
            { it.hidesAddressInCalls },
            { now, on -> now.copy(hidesAddressInCalls = on) },
        )
        Toggle(
            state,
            "In direct files",
            filesDetail(state.settings.hasRelay),
            { it.hidesAddress },
            { now, on -> now.copy(hidesAddress = on) },
        )
    }
    Group("Problem reports") { ProblemReportsRow(state) }
    Group("Links") {
        Toggle(
            state,
            "Show link previews and GIFs",
            "GIF links load from the GIF site, videos and sounds from theirs once you press play. Everything else comes from your homeserver, so the linked site never sees you.",
            { it.linkPreviews },
            { now, on -> now.copy(linkPreviews = on) },
        )
        Toggle(
            state,
            "Preview links in encrypted rooms",
            "Your homeserver sees the link when it makes the preview. The rest of the message stays private.",
            { it.encryptedLinkPreviews },
            { now, on -> now.copy(encryptedLinkPreviews = on) },
        )
    }
}

@Composable
fun AppearancePage(state: AppState, back: () -> Unit) = SettingsPage(
    "Appearance",
    "Text follows the font size in the settings of your phone.",
    back,
) {
    Group("Messages") {
        Toggle(
            state,
            "24-hour clock",
            "Show times like 14:05 instead of 2:05 PM.",
            { it.clock24h },
            { now, on -> now.copy(clock24h = on) },
        )
        Toggle(
            state,
            "Compact mode",
            "Less space between message groups.",
            { it.compact },
            { now, on -> now.copy(compact = on) },
        )
        Toggle(
            state,
            "Show avatars",
            "Profile pictures next to messages.",
            { it.showAvatars },
            { now, on -> now.copy(showAvatars = on) },
        )
        Toggle(
            state,
            "Round profile pictures",
            "Show people and rooms as circles instead of rounded squares.",
            { it.roundAvatars },
            { now, on -> now.copy(roundAvatars = on) },
        )
        Toggle(
            state,
            "Show room changes",
            "Lines like who joined or left, and which settings of the room changed.",
            { it.showRoomChanges },
            { now, on -> now.copy(showRoomChanges = on) },
        )
        Toggle(
            state,
            "Animate GIFs",
            "Play GIFs in the chat. When off they show their first frame.",
            { it.animateGifs },
            { now, on -> now.copy(animateGifs = on) },
        )
    }
    Group("Spaces") {
        Toggle(
            state,
            "Show rooms you have not joined",
            "List every room of a space, dimmed until you join it.",
            { it.showUnjoinedRooms },
            { now, on -> now.copy(showUnjoinedRooms = on) },
        )
        Toggle(
            state,
            "Hide muted rooms",
            "Rooms that never notify you are not in the list.",
            { it.hideMutedRooms },
            { now, on -> now.copy(hideMutedRooms = on) },
        )
    }
}

@Composable
fun CustomizationPage(state: AppState, back: () -> Unit) = SettingsPage(
    "Customization",
    "Fine-tune how Kova moves and sounds. Only on this phone.",
    back,
) {
    Group("Motion") {
        Toggle(
            state,
            "Animations",
            "Pictures, messages and call tiles move to their new place.",
            { it.animations },
            { now, on -> now.copy(animations = on) },
        )
    }
    Group("Sounds") {
        Toggle(
            state,
            "Mute and deafen",
            "When you mute or deafen yourself. Only you hear it.",
            { it.muteSounds },
            { now, on -> now.copy(muteSounds = on) },
        )
    }
}

@Composable
fun GifsPage(state: AppState, back: () -> Unit) {
    SettingsPage(
        "GIFs",
        "Search and send GIFs from Klipy, and keep your own library.",
        back,
    ) {
        GifLibraryGroup(state)
        TagGroup(state)
        Group("Klipy") {
            Note("Needed for Klipy search and trending. Get a free key at partner.klipy.com. It is kept in the key store of your phone.")
            SaveField("API key", {
                state.client.setKlipyKey(it)
                state.toasts.info("Klipy key saved.")
            }, keyboard = Keyboards.Url)
            ActionRow(
                "Remove the key",
                "Klipy search stops working until you add a key again. Your GIF library stays.",
                "Remove",
                {
                    state.client.setKlipyKey(null)
                    state.toasts.info("Klipy key removed.")
                },
                danger = true,
            )
        }
    }
}

@Composable
fun AdvancedPage(state: AppState, back: () -> Unit) = SettingsPage(
    "Advanced",
    "Settings you rarely need to change.",
    back,
) {
    Group("Updates") {
        SwitchRow(
            "Tell me about new versions",
            state.preferences.now.versionNotices,
            { on -> state.preferences.change { it.copy(versionNotices = on) } },
            "Kova asks GitHub once a day, which sees your IP address.",
        )
    }
    Group("Files") {
        Button("Delete cached files", {
            state.overlay = Overlay.Confirm(
                "Delete cached files?",
                "Delete",
                "Pictures and files load again when you open them. Messages and logins stay.",
            ) { state.clearCache() }
        }, kind = ButtonKind.Quiet)
    }
}
