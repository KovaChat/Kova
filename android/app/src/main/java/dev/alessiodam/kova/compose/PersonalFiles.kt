package dev.alessiodam.kova.compose

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.chat.canWrite
import dev.alessiodam.kova.core.PersonalData
import dev.alessiodam.kova.core.PersonalDataChoice
import dev.alessiodam.kova.core.UploadSource
import dev.alessiodam.kova.core.personalData
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.Text
import java.io.File
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

data class PersonalFiles(val data: PersonalData, val count: Int) {
    private val kind get() = if (data.location) "location data" else "personal data"

    val title get() = if (count > 1) "These files contain $kind" else "This file contains $kind"
    val remove get() = "Remove $kind"
    val alwaysRemove get() = "Always remove $kind"
    val keep get() = "Keep $kind"

    fun hint(directly: Boolean): String {
        val several = count > 1
        val text = when {
            !data.location && several -> "They hold a name or a serial number that can lead back to you."
            !data.location -> "It holds a name or a serial number that can lead back to you."
            directly && several -> "Whoever gets them can find out where they were taken."
            directly -> "Whoever gets it can find out where it was taken."
            several -> "Everybody in the room can find out where they were taken."
            else -> "Everybody in the room can find out where it was taken."
        }
        return if (data.removable) text else "$text Kova can't remove it."
    }
}

class PersonalQuestion(val files: PersonalFiles, val directly: Boolean) {
    var answer: PersonalDataChoice? = null
}

fun personalFiles(found: List<PersonalData?>): PersonalFiles? {
    val known = found.filterNotNull()
    if (known.isEmpty()) {
        return null
    }
    val merged = PersonalData(
        location = known.any { it.location },
        identity = known.any { it.identity },
        removable = known.all { it.removable },
    )
    return PersonalFiles(merged, known.size)
}

suspend fun examine(file: File): PersonalData? =
    withContext(Dispatchers.IO) { personalData(UploadSource.Path(file.path)) }

suspend fun AppState.decide(
    files: PersonalFiles?,
    directly: Boolean,
    send: (PersonalDataChoice?) -> Unit,
): Boolean {
    val choice = files?.let { ask(it, directly) ?: return false }
    send(choice)
    return true
}

private suspend fun AppState.ask(files: PersonalFiles, directly: Boolean): PersonalDataChoice? {
    while (!files.data.removable || !preferences.now.alwaysRemovesLocation) {
        if (overlay == null) {
            val question = Overlay.Personal(PersonalQuestion(files, directly))
            overlay = question
            snapshotFlow { overlay }.first { it !== question }
            return question.question.answer
        }
        snapshotFlow { overlay }.first { it == null }
    }
    return PersonalDataChoice.REMOVE
}

// An upload goes to the open room, so an answer that comes after leaving it sends nothing.
fun AppState.decideIn(
    composer: ComposerModel,
    files: PersonalFiles?,
    send: (PersonalDataChoice?) -> Unit,
) {
    if (overlay is Overlay.Personal) {
        return
    }
    scope.launch(start = CoroutineStart.UNDISPATCHED) {
        decide(files, directly = false) { choice ->
            val open = chat
            val conversation = open?.conversations?.firstOrNull { it.composer === composer }
            if (conversation != null && canWrite(open.room, conversation)) {
                send(choice)
            }
        }
    }
}

@Composable
fun PersonalSheet(state: AppState, question: PersonalQuestion, onClosed: () -> Unit) {
    val files = question.files
    Sheet(onClosed, title = files.title) { sheet ->
        val answer = { choice: PersonalDataChoice ->
            if (question.answer == null) {
                question.answer = choice
                sheet.close {}
            }
        }
        Column(
            Modifier.padding(horizontal = Sizes.FieldPadding),
            verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
        ) {
            Text(
                files.hint(question.directly),
                Modifier.padding(bottom = Sizes.Gap),
                style = LocalType.current.label,
            )
            val wide = Modifier.fillMaxWidth()
            if (files.data.removable) {
                Button(
                    files.remove,
                    { answer(PersonalDataChoice.REMOVE) },
                    wide,
                    kind = ButtonKind.Primary,
                )
                Button(files.alwaysRemove, {
                    state.preferences.change { it.copy(alwaysRemovesLocation = true) }
                    answer(PersonalDataChoice.REMOVE)
                }, wide)
            }
            Button(files.keep, { answer(PersonalDataChoice.KEEP) }, wide)
        }
    }
}
