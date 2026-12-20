package dev.alessiodam.kova.calls

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.settings.Volume
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.SwitchRow

@Composable
fun SoundSheet(state: AppState, userId: String, name: String, onClosed: () -> Unit) {
    val volumes = state.call.volumes
    val person = volumes.of(userId)
    val shares = state.call.state?.participants.orEmpty().any {
        it.userId == userId && it.screenShare
    }
    val save = { volumes.save(userId) }
    Sheet(onClosed, title = name) {
        Volume("Volume", person.voice.toInt(), save) {
            volumes.change(userId, volumes.of(userId).copy(voice = it.toUInt()))
        }
        if (shares) {
            Volume("Stream volume", person.stream.toInt(), save) {
                volumes.change(userId, volumes.of(userId).copy(stream = it.toUInt()))
            }
        }
        Volume("Soundboard volume", person.soundboard.toInt(), save) {
            volumes.change(userId, volumes.of(userId).copy(soundboard = it.toUInt()))
        }
        SwitchRow(
            "Mute for me",
            person.muted,
            {
                volumes.change(userId, person.copy(muted = it))
                save()
            },
            detail = "You hear nothing from them. They can't see it.",
        )
    }
}
