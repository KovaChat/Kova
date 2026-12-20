package dev.alessiodam.kova.chat

import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalWindowInfo
import dev.alessiodam.kova.compose.Composer
import dev.alessiodam.kova.compose.ComposerActions
import dev.alessiodam.kova.compose.ComposerModel
import dev.alessiodam.kova.compose.ComposerTask
import dev.alessiodam.kova.compose.Room
import dev.alessiodam.kova.compose.VoiceBar
import dev.alessiodam.kova.compose.makesRoom
import dev.alessiodam.kova.compose.rememberPickers
import dev.alessiodam.kova.compose.rememberRecording
import dev.alessiodam.kova.core.DraftTarget
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.picker.PickerTarget
import dev.alessiodam.kova.picker.insertedText
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.ChatModel
import dev.alessiodam.kova.state.Conversation
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.state.sendGif
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.transfers.rememberDirectSend
import kotlinx.coroutines.flow.first

private const val ONLY_TWO = 2uL

fun canWrite(room: RoomSummary, conversation: Conversation) =
    room.rights.allows(RoomRights::sendMessages) &&
        (conversation.rootId != null || room.replacedBy == null)

@Composable
fun Writing(
    state: AppState,
    chat: ChatModel,
    conversation: Conversation,
    placeholder: String,
    room: Room,
) {
    val composer = conversation.composer
    val recorder = composer.recorder
    val rights = chat.room.rights
    if (conversation.rootId == null && chat.room.replacedBy != null) {
        ReplacedBanner(state, chat.room)
    } else if (recorder != null) {
        VoiceBar(
            recorder,
            composer::discardVoice,
            composer::sendVoice,
            Modifier
                .navigationBarsPadding()
                .imePadding(),
        )
    } else if (!rights.allows(RoomRights::sendMessages)) {
        Banner("You don't have permission to send messages in this room.")
    } else {
        val pickers = rememberPickers(composer.files::add, state.toasts::error)
        val person = chat.room.directUser
            ?.takeIf { conversation.rootId == null && chat.room.joinedMembers <= ONLY_TWO }
        val direct = person?.let {
            rememberDirectSend(state, it) {
                conversation.toNewest()
                composer.showNewest()
            }
        }
        val record = rememberRecording(composer, state.toasts::error)
        val focus = remember { FocusRequester() }
        KeyboardBack(composer, focus)
        Composer(
            composer.text,
            placeholder,
            taskOf(conversation),
            composer.files,
            ComposerActions(
                send = composer::send,
                add = {
                    val polls = rights.allows(RoomRights::sendPolls)
                    state.overlay = Overlay.Add(pickers, direct, composer, polls)
                },
                emoji = { state.overlay = Overlay.Picker(picking(state, chat, conversation)) },
                record = {
                    state.files.stopPlaying()
                    record()
                },
                cancelTask = composer::cancelTask,
            ),
            focus,
            Modifier
                .navigationBarsPadding()
                .imePadding(),
            Modifier.makesRoom(room, composer.step),
        )
    }
}

private fun picking(state: AppState, chat: ChatModel, conversation: Conversation): PickerTarget {
    val composer = conversation.composer
    return PickerTarget(
        { composer.insert(insertedText(it)) },
        { gif, view -> state.sendGif(gif, view, chat.room, conversation) },
        composer::sticker.takeIf { chat.room.rights.allows(RoomRights::sendStickers) },
        picked = { composer.wantsKeyboard = true },
    )
}

@Composable
private fun KeyboardBack(composer: ComposerModel, focus: FocusRequester) {
    val window = LocalWindowInfo.current
    val keyboard = LocalSoftwareKeyboardController.current
    if (composer.wantsKeyboard) {
        LaunchedEffect(composer) {
            snapshotFlow { window.isWindowFocused }.first { it }
            focus.requestFocus()
            keyboard?.show()
            composer.wantsKeyboard = false
        }
    }
}

private fun taskOf(conversation: Conversation): ComposerTask? =
    when (val target = conversation.composer.target) {
        DraftTarget.New -> null
        is DraftTarget.Edit -> ComposerTask(Icons.Edit, "Editing message", "")
        is DraftTarget.Reply -> {
            val message = conversation.message(target.value.value)?.message
            val text = message?.let(::previewText).orEmpty()
            ComposerTask(Icons.Reply, "Replying to ${message?.senderName ?: "a message"}", text)
        }
    }
