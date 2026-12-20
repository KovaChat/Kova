package dev.alessiodam.kova.settings

import android.content.Intent
import android.provider.Settings
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleResumeEffect
import dev.alessiodam.kova.core.NotificationCommand
import dev.alessiodam.kova.core.NotificationMode
import dev.alessiodam.kova.mayNotify
import dev.alessiodam.kova.rooms.modeLabel
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.SwitchRow

@Composable
fun NotificationsPage(state: AppState, onAddEmail: () -> Unit, back: () -> Unit) {
    val rules = state.rules
    val client = state.client
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(mayNotify(context)) }
    LifecycleResumeEffect(Unit) {
        allowed = mayNotify(context)
        onPauseOrDispose {}
    }
    val set = { direct: Boolean, mode: NotificationMode ->
        client.notifications(NotificationCommand.SetDefault(direct, mode))
    }
    SettingsPage(
        "Notifications",
        "What notifies you, synced with your other apps through your homeserver. Rooms and spaces can change this from their menu.",
        back,
    ) {
        Group("This phone") {
            if (!allowed) {
                ActionRow(
                    "Blocked by your phone",
                    "Allow notifications for Kova, or messages and calls stay silent.",
                    "Allow",
                    {
                        context.startActivity(
                            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                                .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName),
                        )
                    },
                    primary = true,
                )
            }
            Toggle(
                state,
                "Show notifications",
                "For new messages. Calls always ring. Only on this phone.",
                { it.notifications },
                { now, on -> now.copy(notifications = on) },
            )
            if (state.push.available) {
                Toggle(
                    state,
                    "While Kova is closed",
                    "Messages and calls arrive through Google's push service. Google sees room and message IDs, never the text.",
                    { it.push },
                    { now, on -> now.copy(push = on) },
                )
                Toggle(
                    state,
                    "Stay silent while I use my computer",
                    "Messages still show up here, without sound or vibration. Calls always ring.",
                    { it.quietBesideComputer },
                    { now, on -> now.copy(quietBesideComputer = on) },
                )
                if (state.push.failed) {
                    Note("Google's push service doesn't answer on this phone. Messages and calls only arrive while Kova is open.")
                }
            } else {
                Note("This build has no push service. Messages and calls only arrive while Kova is open.")
            }
        }
        Group("Direct messages") {
            Note("Every new message, or only mentions and keywords.")
            ModeRows(rules?.directDefault) { set(true, it) }
        }
        Group("Rooms") {
            Note("Rooms with more than two people.")
            ModeRows(rules?.groupDefault) { set(false, it) }
            SwitchRow(
                "@room",
                rules?.roomMentions != false,
                { client.notifications(NotificationCommand.SetRoomMentions(it)) },
                detail = "When someone mentions everyone in a room.",
            )
        }
        Group("Keywords") {
            val words = rules?.keywords.orEmpty()
            if (words.isEmpty()) {
                Note("No keywords yet.")
            }
            words.forEach { word ->
                ActionRow(
                    word,
                    null,
                    "Remove",
                    { client.notifications(NotificationCommand.RemoveKeyword(word)) },
                )
            }
            Note("Messages that contain it notify you like a mention.")
            SaveField("Add a keyword", {
                client.notifications(NotificationCommand.AddKeyword(it))
            }, accept = "Add")
        }
        Group("Emails") { EmailRows(state, onAddEmail) }
    }
}

@Composable
private fun ModeRows(current: NotificationMode?, onChoose: (NotificationMode) -> Unit) {
    NotificationMode.entries.forEach { mode ->
        RadioRow(modeLabel(mode), current == mode, { onChoose(mode) })
    }
}
