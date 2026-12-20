package dev.alessiodam.kova.device.calls

import android.content.Context
import android.media.AudioAttributes
import android.media.MediaPlayer
import dev.alessiodam.kova.R
import dev.alessiodam.kova.calls.MuteSound

private const val NEW_SESSION = 0

// It plays beside the call, so it is also heard by someone who is deafened.
class MuteSoundPlayer(private val context: Context) {
    private var player: MediaPlayer? = null

    // The same attributes as the call, for its output and its volume.
    private val attributes = AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
        .build()

    fun play(sound: MuteSound) {
        player?.release()
        player = MediaPlayer.create(context, file(sound), attributes, NEW_SESSION)?.apply {
            setOnCompletionListener { done ->
                done.release()
                if (player === done) player = null
            }
            start()
        }
    }

    private fun file(sound: MuteSound) = when (sound) {
        MuteSound.MUTE -> R.raw.mute
        MuteSound.UNMUTE -> R.raw.unmute
        MuteSound.DEAFEN -> R.raw.deafen
        MuteSound.UNDEAFEN -> R.raw.undeafen
    }
}
