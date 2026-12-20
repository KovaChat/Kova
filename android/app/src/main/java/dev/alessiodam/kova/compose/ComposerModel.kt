package dev.alessiodam.kova.compose

import android.content.Context
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.CommandAction
import dev.alessiodam.kova.core.Composed
import dev.alessiodam.kova.core.Draft
import dev.alessiodam.kova.core.DraftTarget
import dev.alessiodam.kova.core.MapPlace
import dev.alessiodam.kova.core.MediaDetails
import dev.alessiodam.kova.core.Mention
import dev.alessiodam.kova.core.MessageCommand
import dev.alessiodam.kova.core.MessageId
import dev.alessiodam.kova.core.PersonalDataChoice
import dev.alessiodam.kova.core.PickedFile
import dev.alessiodam.kova.core.PollCommand
import dev.alessiodam.kova.core.Sticker
import dev.alessiodam.kova.core.ThreadCommand
import dev.alessiodam.kova.core.UploadSource
import dev.alessiodam.kova.core.expandShortcodes
import dev.alessiodam.kova.core.finishedShortcode
import dev.alessiodam.kova.core.mentionText
import dev.alessiodam.kova.core.parseCommand
import dev.alessiodam.kova.device.media.VoiceRecorder
import dev.alessiodam.kova.ui.Toasts
import kotlinx.coroutines.CoroutineScope

private const val NOT_ALLOWED = "You don't have permission to do that in this room."
private const val VOICE_NAME = "voice-message.ogg"

@Stable
class ComposerModel(
    context: Context,
    scope: CoroutineScope,
    toasts: Toasts,
    private val client: ClientInterface,
    private val roomId: String,
    private val rootId: String?,
    private val completer: Completer,
    private val decide: (ComposerModel, PersonalFiles?, (PersonalDataChoice?) -> Unit) -> Unit,
    private val run: (CommandAction, ComposerModel) -> String?,
) {
    val text = TextFieldState()
    val files = PendingFiles(context, scope, toasts::error)
    var target by mutableStateOf<DraftTarget>(DraftTarget.New)
        private set
    var sent by mutableIntStateOf(0)
        private set
    var step by mutableStateOf(Step())
        private set
    private var saved = Draft("", DraftTarget.New)
    var recorder by mutableStateOf<VoiceRecorder?>(null)
    var completion by mutableStateOf<Completion?>(null)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var wantsKeyboard by mutableStateOf(false)
    private val mentions = LinkedHashSet<Mention>()
    private var typing = false

    fun reply(id: MessageId) {
        target = DraftTarget.Reply(id)
        stepped()
    }

    fun edit(id: MessageId, body: String) {
        target = DraftTarget.Edit(id)
        text.setTextAndPlaceCursorAtEnd(body)
        stepped()
    }

    fun cancelTask() {
        if (target is DraftTarget.Edit) {
            text.clearText()
        }
        target = DraftTarget.New
        stepped()
    }

    fun send() {
        val takesFiles = target !is DraftTarget.Edit && files.ready
        decide(this, files.personal.takeIf { takesFiles }, ::send)
    }

    private fun send(choice: PersonalDataChoice?) {
        val body = text.trimmed()
        val task = target
        if (task is DraftTarget.Edit) {
            if (body.isEmpty()) {
                return
            }
            client.edit(task.value, expanded(body), takeMentions())
        } else if (!compose(body, choice)) {
            return
        }
        text.clearText()
        target = DraftTarget.New
        stepped(sends = task !is DraftTarget.Edit)
        textChanged()
        storeDraft()
    }

    private fun stepped(sends: Boolean = false) {
        step = Step(step.count + 1, sends)
    }

    fun discardVoice() {
        recorder?.discard()
        recorder = null
    }

    fun sendVoice() {
        val clip = recorder?.finish()
        recorder = null
        if (clip == null) {
            error = "The recording is empty."
            return
        }
        upload(UploadSource.Data(clip.ogg, VOICE_NAME), null, clip.details, null)
        sent += 1
    }

    fun insert(words: String) = text.edit { replace(selection.min, selection.max, words) }

    fun sticker(sticker: Sticker) {
        if (rootId == null) {
            client.sendSticker(sticker)
        } else {
            client.thread(ThreadCommand.SendSticker(sticker))
        }
        sent += 1
    }

    fun showNewest() {
        sent += 1
    }

    fun poll(command: PollCommand) =
        if (rootId == null) client.poll(command) else client.thread(ThreadCommand.Poll(command))

    fun share(place: MapPlace, name: String) = if (rootId == null) {
        client.message(MessageCommand.ShareLocation(place, name))
    } else {
        client.thread(ThreadCommand.ShareLocation(place, name))
    }

    fun sendText(body: String) = post(body, (target as? DraftTarget.Reply)?.value)

    suspend fun complete() {
        error = null
        val selection = text.selection
        if (!selection.collapsed) {
            completion = null
            return
        }
        val before = text.text.substring(0, selection.start)
        val finished = finishedShortcode(before, completer.tone)
        if (finished != null) {
            replaceBefore(finished.units.toInt(), finished.text)
        }
        completion = if (finished == null) completer.complete(before, roomId) else null
    }

    fun accept(item: CompletionItem) {
        val units = completion?.units ?: return
        (item as? CompletionItem.Person)?.let { mentions.add(it.mention) }
        replaceBefore(units, item.insert)
        completion = null
    }

    fun mention(mention: Mention) {
        mentions.add(mention)
        insert(mentionText(mention) + " ")
    }

    private fun replaceBefore(units: Int, words: String) = text.edit {
        val end = selection.start
        replace((end - units).coerceAtLeast(0), end, words)
    }

    private fun compose(body: String, choice: PersonalDataChoice?): Boolean {
        val replyTo = (target as? DraftTarget.Reply)?.value
        if (files.files.isNotEmpty()) {
            return sendNew(expanded(body), replyTo, choice)
        }
        return when (val composed = parseCommand(expanded(body))) {
            is Composed.Message -> sendNew(composed.text, replyTo, choice)
            is Composed.Invalid -> {
                error = composed.hint
                false
            }
            is Composed.Command -> {
                val name = body.drop(1).takeWhile { !it.isWhitespace() }
                error = if (completer.allows(name)) run(composed.action, this) else NOT_ALLOWED
                error == null
            }
        }
    }

    private fun expanded(body: String) = expandShortcodes(body, completer.tone) ?: body

    private fun takeMentions() = mentions.toList().also { mentions.clear() }

    private fun sendNew(body: String, replyTo: MessageId?, choice: PersonalDataChoice?): Boolean {
        if (!files.ready || body.isEmpty() && files.files.isEmpty()) {
            return false
        }
        val taken = files.take()
        if (taken.size == 1 && replyTo == null) {
            val (source, details) = taken.single()
            upload(source, body.ifEmpty { null }, details, choice)
        } else {
            if (body.isNotEmpty()) {
                post(body, replyTo)
            }
            if (taken.isNotEmpty()) {
                upload(taken, choice)
            }
        }
        sent += 1
        return true
    }

    private fun upload(
        source: UploadSource,
        caption: String?,
        details: MediaDetails?,
        choice: PersonalDataChoice?,
    ) = if (rootId == null) {
        client.upload(source, choice, caption, emptyList(), details)
    } else {
        client.thread(ThreadCommand.Upload(source, choice, caption, emptyList(), details))
    }

    private fun upload(files: List<PickedFile>, choice: PersonalDataChoice?) = if (rootId == null) {
        client.uploadFiles(files, choice)
    } else {
        client.thread(ThreadCommand.UploadFiles(files, choice))
    }

    fun textChanged() {
        val writes = text.text.isNotEmpty()
        if (!writes) {
            mentions.clear()
        }
        if (rootId == null && writes != typing) {
            typing = writes
            client.typing(writes)
        }
    }

    fun draftLoaded(draft: Draft) {
        val untouched = currentDraft() == saved &&
            (text.text.isNotEmpty() || target == DraftTarget.New)
        if (untouched && draft != saved) {
            text.setTextAndPlaceCursorAtEnd(draft.text)
            target = draft.target
            saved = draft
        }
    }

    fun storeDraft() {
        val draft = currentDraft()
        if (draft != saved) {
            saved = draft
            client.saveDraft(roomId, rootId, draft)
        }
    }

    private fun currentDraft(): Draft {
        val body = text.text.toString()
        return Draft(body, if (body.isEmpty()) DraftTarget.New else target)
    }

    private fun post(body: String, replyTo: MessageId?) = if (rootId == null) {
        client.send(body, replyTo, takeMentions())
    } else {
        client.thread(ThreadCommand.Send(body, replyTo, takeMentions()))
    }
}
