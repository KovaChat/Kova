package dev.alessiodam.kova.settings

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.OwnProfile
import dev.alessiodam.kova.core.ProfileCommand
import java.time.DateTimeException
import java.time.ZoneId

@Stable
class ProfileEditor {
    val name = TextFieldState()
    val pronouns = TextFieldState()
    val status = TextFieldState()
    val timeZone = TextFieldState()
    var showsTime by mutableStateOf(false)
    var problem by mutableStateOf<String?>(null)
        private set
    private var known by mutableStateOf<OwnProfile?>(null)
    private val fields = listOf(name, pronouns, status, timeZone)

    fun fill(own: OwnProfile) {
        val before = known
        val old = before?.let(::texts)
        known = own
        texts(own).forEachIndexed { index, text ->
            if (old == null || fields[index].trimmed() == old[index]) {
                fields[index].setTextAndPlaceCursorAtEnd(text)
            }
        }
        if (before == null || (before.timeZone != null) == showsTime) {
            showsTime = own.timeZone != null
        }
    }

    fun reset() {
        val own = known ?: return
        known = null
        problem = null
        fill(own)
    }

    fun changes(): List<ProfileCommand> {
        val own = known ?: return emptyList()
        val zone = timeZone.given().takeIf { showsTime }
        return buildList {
            if (name.trimmed() != own.name.orEmpty()) add(ProfileCommand.SetName(name.trimmed()))
            if (pronouns.given() != own.pronouns) add(ProfileCommand.SetPronouns(pronouns.given()))
            if (zone != own.timeZone) add(ProfileCommand.SetTimeZone(zone))
            if (status.given() != own.status) add(ProfileCommand.SetPresence(own.presence, status.given()))
        }
    }

    fun check(): Boolean {
        val valid = !showsTime || isZone(timeZone.trimmed())
        problem = if (valid) null else "That time zone isn't known. Use a name like Europe/Rome."
        return valid
    }
}

private fun TextFieldState.given() = trimmed().ifEmpty { null }

private fun texts(own: OwnProfile) = listOf(
    own.name.orEmpty(),
    own.pronouns.orEmpty(),
    own.status.orEmpty(),
    own.timeZone ?: ZoneId.systemDefault().id,
)

private fun isZone(zone: String) = try {
    ZoneId.of(zone)
    true
} catch (_: DateTimeException) {
    false
}
