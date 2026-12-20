package dev.alessiodam.kova.spaces

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.RoomEvent
import dev.alessiodam.kova.core.RoomVersion
import dev.alessiodam.kova.login.Labeled
import dev.alessiodam.kova.ui.Choices
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Note

private const val SHOWN_VERSIONS = 5

@Stable
class Advanced(answer: RoomEvent.Versions) {
    private val default = answer.default
    val versions: List<RoomVersion> = answer.available.filter { it.stable }
        .sortedBy { it.id.toIntOrNull() ?: Int.MAX_VALUE }
        .takeLast(SHOWN_VERSIONS)
    var chosen by mutableStateOf(versions.indexOfFirst { it.id == default })
    val creators = TextFieldState()
    val extraCreators get() = versions.getOrNull(chosen)?.extraCreators == true
    val version get() = versions.getOrNull(chosen)?.id?.takeIf { it != default }
    val users get() = if (extraCreators) creators.trimmed().split(',', ' ').filter { it.isNotBlank() } else emptyList()
    val problem get() = users.firstOrNull { !isUserId(it) }
        ?.let { "$it is not a Matrix ID like @name:example.org." }
}

fun isUserId(text: String) = text.startsWith('@') &&
    text.drop(1).substringBefore(':', "").isNotEmpty() && text.substringAfter(':', "").isNotEmpty()

@Composable
fun AdvancedFields(model: Advanced) {
    Labeled("Room version") {
        Choices(model.versions.map { it.id }, model.chosen) { model.chosen = it }
    }
    if (model.extraCreators) {
        Labeled("Other creators") {
            Field(
                model.creators,
                "@name:example.org, @other:example.org",
                keyboard = Keyboards.Url,
            )
        }
        Note("They get the same rank as you, above every admin, and nobody can take it away.")
    }
}
