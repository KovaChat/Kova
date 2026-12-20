package dev.alessiodam.kova.calls

import android.content.Context
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateMapOf
import androidx.core.content.edit
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.PersonVolume

private const val NORMAL = 100u
private val Normal = PersonVolume(false, NORMAL, NORMAL, NORMAL)

@Stable
class Volumes(context: Context, private val client: ClientInterface) {
    private val file = context.getSharedPreferences("call_volumes", Context.MODE_PRIVATE)
    private val people = mutableStateMapOf<String, PersonVolume>()

    init {
        file.all.forEach { (userId, saved) -> readVolume(saved)?.let { people[userId] = it } }
        client.setPersonVolumes(people.toMap())
    }

    fun of(userId: String): PersonVolume = people[userId] ?: Normal

    fun change(userId: String, volume: PersonVolume) {
        if (volume == Normal) people.remove(userId) else people[userId] = volume
        client.setPersonVolumes(people.toMap())
    }

    fun save(userId: String) = file.edit {
        val volume = people[userId]
        if (volume == null) remove(userId) else putString(userId, writtenVolume(volume))
    }
}

internal fun writtenVolume(volume: PersonVolume) =
    "${volume.muted} ${volume.voice} ${volume.stream} ${volume.soundboard}"

internal fun readVolume(saved: Any?): PersonVolume? {
    val parts = (saved as? String)?.split(' ') ?: return null
    if (parts.size !in 3..4) return null
    return PersonVolume(
        parts[0].toBooleanStrictOrNull() ?: return null,
        parts[1].toUIntOrNull() ?: return null,
        parts[2].toUIntOrNull() ?: return null,
        if (parts.size == 3) NORMAL else parts[3].toUIntOrNull() ?: return null,
    )
}
