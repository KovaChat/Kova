package dev.alessiodam.kova.calls

import android.content.Context
import android.net.Uri
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.compose.copyForUpload
import dev.alessiodam.kova.compose.sizeOf
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Sound
import dev.alessiodam.kova.core.SoundCommand
import dev.alessiodam.kova.core.SoundDraft
import dev.alessiodam.kova.core.SoundEvent
import dev.alessiodam.kova.core.SoundPack
import dev.alessiodam.kova.core.SoundPlace
import dev.alessiodam.kova.core.Soundboard
import dev.alessiodam.kova.core.UploadSource
import dev.alessiodam.kova.ui.Toasts
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

private const val MAX_SOURCE_BYTES = 64L * 1024 * 1024

@Stable
class SoundEditor(val place: SoundPlace, val sound: Sound? = null) {
    val name = TextFieldState(sound?.name.orEmpty())
    var emoji by mutableStateOf(sound?.emoji)
    var draft by mutableStateOf<SoundDraft?>(null)
        private set
    var cut by mutableStateOf(cutOf(0))
    var saving by mutableStateOf(false)
    val ready get() = !saving && name.trimmed().isNotEmpty() && (sound != null || draft != null)

    fun opened(found: SoundDraft) {
        draft = found
        cut = cutOf(found.durationMs.toLong())
        name.setTextAndPlaceCursorAtEnd(found.name)
    }
}

@Stable
class SoundboardModel(
    private val context: Context,
    private val client: ClientInterface,
    private val scope: CoroutineScope,
    private val toasts: Toasts,
) {
    var open by mutableStateOf(false)
        private set
    var board by mutableStateOf<Soundboard?>(null)
        private set
    var editor by mutableStateOf<SoundEditor?>(null)
        private set
    var preview by mutableStateOf<Int?>(null)
        private set
    var played by mutableStateOf<Sound?>(null)
        private set
    private var previews = 0
    private var roomId: String? = null
    private val opening = ArrayDeque<Pair<SoundEditor, File>>()

    fun toggle(room: String) {
        if (open) {
            close()
        } else {
            open = true
            roomId = room
            client.sounds(SoundCommand.Load(room))
        }
    }

    fun close() {
        leaveEditor()
        open = false
    }

    fun reset() {
        close()
        board = null
        preview = null
        played = null
    }

    fun play(sound: Sound) {
        played = sound
        client.playSound(sound)
    }

    fun edit(place: SoundPlace, sound: Sound) {
        editor = SoundEditor(place, sound)
    }

    fun add(place: SoundPlace, address: Uri) {
        val next = SoundEditor(place)
        editor = next
        scope.launch {
            val problem = if (sizeOf(context, address) > MAX_SOURCE_BYTES) {
                "Pick a file of at most 64 MB."
            } else {
                val file = copyForUpload(context, address)?.let(::File)
                when {
                    file == null -> "Couldn't read that file."
                    editor !== next -> {
                        delete(file)
                        null
                    }
                    else -> {
                        opening += next to file
                        client.sounds(SoundCommand.Open(UploadSource.Path(file.path)))
                        null
                    }
                }
            }
            if (problem != null && editor === next) {
                editor = null
                toasts.error(problem)
            }
        }
    }

    fun leaveEditor() {
        val left = editor ?: return
        editor = null
        stopPreview()
        if (left.sound == null) {
            client.sounds(SoundCommand.Close)
        }
    }

    fun save(edited: SoundEditor) {
        val name = edited.name.trimmed()
        val sound = edited.sound
        val (start, end) = edited.cut.part
        stopPreview()
        edited.saving = true
        client.sounds(
            if (sound == null) {
                SoundCommand.Save(edited.place, name, edited.emoji, start.toULong(), end.toULong())
            } else {
                SoundCommand.Edit(edited.place, sound.shortcode, name, edited.emoji)
            },
        )
    }

    fun preview(edited: SoundEditor) {
        val (start, end) = edited.cut.part
        client.sounds(
            edited.sound?.let(SoundCommand::PreviewSound)
                ?: SoundCommand.Preview(start.toULong(), end.toULong()),
        )
    }

    fun stopPreview() {
        if (preview != null) {
            client.sounds(SoundCommand.StopPreview)
        }
    }

    fun handle(event: SoundEvent) {
        when (event) {
            is SoundEvent.Board -> if (event.value.roomId == roomId) board = event.value
            is SoundEvent.Opened -> opened(event.value)
            is SoundEvent.Previewing -> preview = if (event.value) ++previews else null
            is SoundEvent.Saved -> editor?.takeIf { it.saving }?.let { saved ->
                saved.saving = false
                if (event.value) {
                    editor = null
                }
            }
        }
    }

    private fun opened(draft: SoundDraft?) {
        val (wanted, file) = opening.removeFirstOrNull() ?: return
        delete(file)
        when {
            editor !== wanted -> if (opening.isEmpty()) client.sounds(SoundCommand.Close)
            draft == null -> editor = null
            else -> wanted.opened(draft)
        }
    }

    private fun delete(file: File) {
        scope.launch(Dispatchers.IO) { file.parentFile?.deleteRecursively() }
    }
}

@Immutable
data class SoundSection(
    val title: String?,
    val pack: SoundPack?,
    val sounds: List<Sound>,
    val adds: SoundPlace?,
)

fun soundSections(board: Soundboard, roomName: String): List<SoundSection> {
    val packs = board.packs.map { pack ->
        val place = SoundPlace(board.roomId, pack.roomId, pack.stateKey)
        SoundSection(pack.name, pack, pack.sounds, place.takeIf { pack.canEdit })
    }
    val here = board.packs.any { it.roomId == board.roomId && it.canEdit }
    if (here || !board.canAdd) {
        return packs
    }
    val place = SoundPlace(board.roomId, board.roomId, "")
    return packs + SoundSection(roomName.takeIf { packs.isNotEmpty() }, null, emptyList(), place)
}
