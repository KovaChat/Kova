package dev.alessiodam.kova.media

import android.content.Context
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.MediaCommand
import dev.alessiodam.kova.core.MediaEvent
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.device.media.ClipPlayer
import dev.alessiodam.kova.device.media.openElsewhere
import dev.alessiodam.kova.device.media.saveForUser
import dev.alessiodam.kova.device.media.share
import dev.alessiodam.kova.ui.Toasts
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

enum class Use { Save, Share, Open, Play, Voice }

private val Use.plays get() = this == Use.Play || this == Use.Voice

@Stable
class MediaFiles(
    private val context: Context,
    private val client: ClientInterface,
    private val toasts: Toasts,
    private val scope: CoroutineScope,
) {
    private val createdPlayer = lazy { ClipPlayer(context, scope) }
    val player by createdPlayer
    var voiceSpeed by mutableFloatStateOf(1f)
    val loading = mutableStateMapOf<String, Float>()
    private val waiting = HashMap<String, Pair<Use, String>>()
    private val open = HashMap<String, File>()

    fun use(media: MediaRef, name: String, use: Use) {
        if (use.plays) {
            forgetPlays()
        }
        val file = open[media.key]
        if (file != null) {
            take(media.key, file, name, use)
            return
        }
        waiting[media.key] = use to name
        if (media.key !in loading) {
            loading[media.key] = 0f
            client.media(MediaCommand.Open(media))
        }
    }

    fun handle(event: MediaEvent) {
        when (event) {
            is MediaEvent.Progress -> event.total?.takeIf { it > 0uL }?.let { total ->
                if (event.key in loading) {
                    loading[event.key] = event.received.toFloat() / total.toFloat()
                }
            }
            is MediaEvent.Opened -> {
                if (loading.remove(event.key) == null) {
                    return
                }
                val file = File(event.path)
                open[event.key] = file
                waiting.remove(event.key)?.let { (use, name) -> take(event.key, file, name, use) }
            }
            is MediaEvent.Failed -> {
                loading.remove(event.key)
                if (waiting.remove(event.key) != null) {
                    toasts.error(event.error.message)
                }
            }
            else -> Unit
        }
    }

    fun stopPlaying() {
        forgetPlays()
        if (createdPlayer.isInitialized()) {
            player.stop()
        }
    }

    fun close() {
        stopPlaying()
        (open.keys + loading.keys).forEach { client.media(MediaCommand.Close(it)) }
        waiting.clear()
        loading.clear()
        open.clear()
    }

    private fun forgetPlays() = waiting.values.removeAll { (use, _) -> use.plays }

    private fun take(key: String, file: File, name: String, use: Use) {
        when (use) {
            Use.Play -> player.play(key, file, 1f)
            Use.Voice -> player.play(key, file, voiceSpeed)
            Use.Save -> act("Couldn't save the file. Check the free space of your phone.") {
                (saveForUser(context, file, name) != null)
                    .also { if (it) toasts.info("Saved to your phone.") }
            }
            Use.Share -> act("Couldn't share the file.") { share(context, file, name) }
            Use.Open -> act("There is no app on this phone that opens this file.") {
                openElsewhere(context, file, name)
            }
        }
    }

    private fun act(problem: String, action: suspend () -> Boolean) {
        scope.launch {
            if (!action()) {
                toasts.error(problem)
            }
        }
    }
}
