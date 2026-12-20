package dev.alessiodam.kova.device.media

import android.content.Context
import android.net.Uri
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.VideoSize
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

private const val POSITION_INTERVAL_MS = 100L
private val DecoderErrors = setOf(
    PlaybackException.ERROR_CODE_DECODER_INIT_FAILED,
    PlaybackException.ERROR_CODE_DECODING_FAILED,
)

data class Playback(
    val key: String,
    val playing: Boolean = false,
    val positionMs: Long = 0,
    val durationMs: Long? = null,
    val width: Int = 0,
    val height: Int = 0,
    val failed: Boolean = false,
)

@OptIn(UnstableApi::class)
class ClipPlayer(context: Context, private val scope: CoroutineScope) : Player.Listener {
    private val current = MutableStateFlow<Playback?>(null)
    private var following: Job? = null

    @Volatile
    private var softwareOnly = false
    val playback = current.asStateFlow()
    val player: ExoPlayer = ExoPlayer.Builder(context)
        .setRenderersFactory(
            DefaultRenderersFactory(context)
                .setEnableDecoderFallback(true)
                .setMediaCodecSelector { type, secure, tunneling ->
                    val found = MediaCodecSelector.DEFAULT.getDecoderInfos(type, secure, tunneling)
                    if (softwareOnly) found.sortedByDescending { it.softwareOnly } else found
                },
        )
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(C.USAGE_MEDIA)
                .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
                .build(),
            true,
        )
        .setHandleAudioBecomingNoisy(true)
        .build()
        .also { it.addListener(this) }

    fun play(key: String, file: File, speed: Float) {
        softwareOnly = false
        current.value = Playback(key)
        player.setMediaItem(MediaItem.fromUri(Uri.fromFile(file)))
        player.setPlaybackSpeed(speed)
        player.prepare()
        player.play()
    }

    fun toggle() {
        if (player.isPlaying) {
            player.pause()
            return
        }
        if (player.playbackState == Player.STATE_ENDED) player.seekTo(0)
        player.play()
    }

    fun seek(positionMs: Long) {
        player.seekTo(positionMs)
        current.update { it?.copy(positionMs = positionMs) }
    }

    fun setSpeed(speed: Float) = player.setPlaybackSpeed(speed)

    fun stop() {
        player.stop()
        player.clearMediaItems()
        current.value = null
    }

    fun release() {
        following?.cancel()
        current.value = null
        player.release()
    }

    override fun onIsPlayingChanged(isPlaying: Boolean) {
        report()
        following?.cancel()
        if (isPlaying) {
            following = scope.launch {
                while (true) {
                    delay(POSITION_INTERVAL_MS)
                    report()
                }
            }
        }
    }

    override fun onPlaybackStateChanged(playbackState: Int) = report()

    override fun onVideoSizeChanged(videoSize: VideoSize) = current.update {
        it?.copy(width = videoSize.width, height = videoSize.height)
    }

    override fun onPlayerError(error: PlaybackException) {
        if (error.errorCode in DecoderErrors && !softwareOnly) {
            softwareOnly = true
            player.prepare()
            return
        }
        current.update { it?.copy(playing = false, failed = true) }
    }

    private fun report() = current.update {
        val length = player.duration.takeIf { known -> known != C.TIME_UNSET }
        it?.copy(
            playing = player.isPlaying,
            positionMs = player.currentPosition.coerceAtMost(length ?: Long.MAX_VALUE),
            durationMs = length,
        )
    }
}
