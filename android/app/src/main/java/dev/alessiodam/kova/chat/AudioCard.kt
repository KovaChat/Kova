package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.Audio
import dev.alessiodam.kova.device.media.Playback
import dev.alessiodam.kova.media.MediaFiles
import dev.alessiodam.kova.media.PlayButton
import dev.alessiodam.kova.media.Seeker
import dev.alessiodam.kova.media.Use
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.position

private val CardWidth = 360.dp
private val BarWidth = 3.dp
private val BarGap = 2.dp
private val WaveHeight = 32.dp
private val SmallestBar = 2.dp
private const val LOUDEST = 1024f
private val Speeds = listOf(1f, 1.5f, 2f)

@Composable
fun AudioCard(audio: Audio, files: MediaFiles) {
    val playback by files.player.playback.collectAsState()
    val current = playback?.takeIf { it.key == audio.media.key }
    val progress = files.loading[audio.media.key]
    Row(
        Modifier
            .padding(top = Sizes.Gap / 2)
            .widthIn(max = CardWidth)
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(Palette.Field),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        PlayButton(current) {
            if (current == null) {
                files.use(audio.media, audio.name, if (audio.voice) Use.Voice else Use.Play)
            } else {
                files.player.toggle()
            }
        }
        Column(Modifier.weight(1f)) {
            if (!audio.voice) {
                Line(audio.name, Modifier.padding(top = Sizes.Gap / 2))
            }
            val waveform = audio.waveform
            if (audio.voice && !waveform.isNullOrEmpty()) {
                Waveform(waveform, current, files)
            } else if (current != null) {
                Seeker(current) { files.player.seek(it) }
            }
            Line(
                progress?.let(::loadingText) ?: timeText(audio, current),
                Modifier.padding(bottom = Sizes.Gap / 2),
                style = LocalType.current.small,
            )
        }
        if (audio.voice) {
            val speed = files.voiceSpeed
            Box(
                Modifier
                    .defaultMinSize(Sizes.Row, Sizes.Row)
                    .clickable(onClickLabel = "Change the speed") {
                        val next = Speeds[(Speeds.indexOf(speed) + 1) % Speeds.size]
                        files.voiceSpeed = next
                        if (current != null) files.player.setSpeed(next)
                    },
                contentAlignment = Alignment.Center,
            ) {
                Line(
                    if (speed % 1f == 0f) "${speed.toInt()}x" else "${speed}x",
                    style = LocalType.current.label,
                )
            }
        } else {
            IconButton(
                Icons.Download,
                "Download ${audio.name}",
                { files.use(audio.media, audio.name, Use.Save) },
            )
        }
    }
}

private fun timeText(audio: Audio, playback: Playback?): String {
    val length = playback?.durationMs?.toULong() ?: audio.durationMs
    return when {
        playback?.failed == true -> "Couldn't play this file."
        playback != null ->
            durationLabel(playback.positionMs.coerceAtLeast(0).toULong()) + " / " +
                durationLabel(length)
        audio.voice -> durationLabel(length)
        else -> listOfNotNull(length?.let(::durationLabel), sizeLabel(audio.size))
            .filter { it.isNotEmpty() }
            .joinToString()
    }
}

@Composable
private fun Waveform(levels: List<UShort>, playback: Playback?, files: MediaFiles) {
    val length = playback?.durationMs ?: 0L
    val played = if (length > 0) (playback?.positionMs ?: 0L).toFloat() / length else 0f
    Box(
        Modifier
            .padding(top = Sizes.Gap / 2)
            .fillMaxWidth()
            .height(WaveHeight)
            .then(
                if (length > 0) {
                    Modifier.semantics {
                        position("Position", played) { files.player.seek((it * length).toLong()) }
                    }
                } else {
                    Modifier
                },
            )
            .pointerInput(length) {
                if (length > 0) {
                    detectTapGestures { files.player.seek((it.x / size.width * length).toLong()) }
                }
            }
            .drawBehind {
                val step = (BarWidth + BarGap).toPx()
                val count = (size.width / step).toInt().coerceAtLeast(1)
                repeat(count) { index ->
                    val level = levels[index * levels.size / count].toFloat() / LOUDEST
                    val height = (level.coerceIn(0f, 1f) * size.height)
                        .coerceAtLeast(SmallestBar.toPx())
                    val done = index.toFloat() / count < played
                    drawRoundRect(
                        if (done) Palette.Text else Palette.Dim,
                        Offset(index * step, (size.height - height) / 2),
                        Size(BarWidth.toPx(), height),
                        CornerRadius(BarWidth.toPx() / 2),
                    )
                }
            },
    )
}
