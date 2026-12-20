package dev.alessiodam.kova.calls

import android.os.SystemClock
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import dev.alessiodam.kova.core.CallElsewhere
import dev.alessiodam.kova.core.CallState
import dev.alessiodam.kova.core.CameraResolution
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.DeviceChoice
import dev.alessiodam.kova.state.Choices

val LocalCall = staticCompositionLocalOf<CallModel?> { null }

@Stable
class CallModel(
    private val client: ClientInterface,
    val volumes: Volumes,
    val sounds: SoundboardModel,
    private val onChoice: (MuteSound) -> Unit,
) {
    var state by mutableStateOf<CallState?>(null)
        private set
    var open by mutableStateOf(false)
        private set
    var small by mutableStateOf(false)
    var startedAt by mutableStateOf<Long?>(null)
        private set
    var focused by mutableStateOf<String?>(null)
    var elsewhere by mutableStateOf<CallElsewhere?>(null)
    private var asked = AskedSound()
    private var muted = false
    private var deafened = false
    private var shownVideo = true
    private var visible = true

    fun update(next: CallState?) {
        val before = state
        val starts = next != null && next.roomId != before?.roomId
        if (starts || next == null) {
            startedAt = null
            focused = null
            shownVideo = true
            sounds.reset()
            asked = AskedSound()
            open = starts
        }
        if (next != null) {
            if (startedAt == null) {
                startedAt = next.connectedAt?.let { SystemClock.elapsedRealtime() - it.toLong() }
            }
            if (starts) {
                restoreAudio(next)
            }
            asked.answer(next.muted, next.deafened)?.let(onChoice)
            dropStaleFocus(next)
        }
        state = next
        syncVideo()
    }

    fun show(shown: Boolean) {
        open = shown
        syncVideo()
    }

    fun appShown(shown: Boolean) {
        visible = shown
        syncVideo()
    }

    fun watch(device: String, watch: Boolean) {
        client.watchStream(device, watch)
        focused = if (watch) screenKey(device) else null
    }

    fun toggleMute() {
        state?.let { mute(!it.muted) }
    }

    fun mute(on: Boolean) {
        if (state?.muted != !on) return
        muted = on
        asked.muted = on
        client.setMuted(on)
    }

    fun toggleDeafen() {
        val now = state ?: return
        deafened = !now.deafened
        asked.deafened = deafened
        client.setDeafened(deafened)
    }

    fun apply(choices: Choices) = client.setCallDevices(
        DeviceChoice(
            null,
            null,
            null,
            CameraResolution.P720,
            choices.inputVolume.toUInt(),
            choices.outputVolume.toUInt(),
            choices.noiseSuppression,
        ),
    )

    fun voice(roomId: String, userId: String): Voice? = state
        ?.takeIf { it.roomId == roomId }
        ?.participants
        ?.filter { it.userId == userId }
        ?.let(::voiceOf)

    private fun restoreAudio(next: CallState) {
        if (deafened && !next.deafened) {
            client.setDeafened(true)
        } else if (muted && !next.muted) {
            client.setMuted(true)
        }
    }

    private fun dropStaleFocus(next: CallState) {
        if (tiles(next).none { it.key == focused }) {
            focused = null
        }
    }

    private fun syncVideo() {
        if (state == null) {
            return
        }
        val shown = open && visible
        if (shown != shownVideo) {
            shownVideo = shown
            client.showVideo(shown)
        }
    }
}
