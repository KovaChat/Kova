package dev.alessiodam.kova.media

import android.view.SurfaceView
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.viewinterop.AndroidView
import dev.alessiodam.kova.chat.durationLabel
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.device.media.Playback
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Slider
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.Text
import kotlinx.coroutines.delay

private const val HIDE_AFTER_MS = 3_000L

@Composable
fun VideoScreen(
    media: MediaRef,
    name: String,
    place: String?,
    files: MediaFiles,
    onClose: () -> Unit,
) {
    val playback by files.player.playback.collectAsState()
    val current = playback?.takeIf { it.key == media.key }
    var bars by remember { mutableStateOf(true) }
    LaunchedEffect(media) { files.use(media, name, Use.Play) }
    DisposableEffect(media) { onDispose { files.stopPlaying() } }
    val view = LocalView.current
    DisposableEffect(current?.playing) {
        view.keepScreenOn = current?.playing == true
        onDispose { view.keepScreenOn = false }
    }
    LaunchedEffect(bars, current?.playing) {
        if (bars && current?.playing == true) {
            delay(HIDE_AFTER_MS)
            bars = false
        }
    }
    Box(
        Modifier
            .fillMaxSize()
            .background(Palette.Background)
            .clickable(interactionSource = null, indication = null) { bars = !bars },
        contentAlignment = Alignment.Center,
    ) {
        val known = current != null && current.width > 0 && current.height > 0
        val shape = if (known) {
            Modifier.aspectRatio(current.width.toFloat() / current.height)
        } else {
            Modifier.fillMaxSize()
        }
        AndroidView(
            { context -> SurfaceView(context).also(files.player.player::setVideoSurfaceView) },
            shape,
            onRelease = files.player.player::clearVideoSurfaceView,
        )
        when {
            current?.failed == true -> Text("Couldn't play this video. Save it and try another app.")
            !known -> Spinner()
        }
        if (bars) {
            TopBar(media, name, place, files, onClose, Modifier.align(Alignment.TopCenter))
            current?.let { Controls(it, files, Modifier.align(Alignment.BottomCenter)) }
        }
    }
}

@Composable
private fun TopBar(
    media: MediaRef,
    name: String,
    place: String?,
    files: MediaFiles,
    onClose: () -> Unit,
    modifier: Modifier,
) {
    Row(
        modifier
            .fillMaxWidth()
            .background(Palette.Scrim)
            .statusBarsPadding()
            .padding(horizontal = Sizes.Gap / 2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(Icons.Close, "Close", onClose, color = Palette.TextBright)
        Line(
            name,
            Modifier
                .weight(1f)
                .padding(horizontal = Sizes.Gap),
            style = LocalType.current.title,
        )
        place?.let { PlaceLabel(it) }
        IconButton(
            Icons.Download,
            "Download",
            { files.use(media, name, Use.Save) },
            color = Palette.TextBright,
        )
    }
}

@Composable
private fun Controls(playback: Playback, files: MediaFiles, modifier: Modifier) {
    Column(
        modifier
            .fillMaxWidth()
            .background(Palette.Scrim)
            .navigationBarsPadding()
            .padding(horizontal = Sizes.Padding),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PlayButton(playback) { files.player.toggle() }
            Seeker(playback, Modifier.weight(1f)) { files.player.seek(it) }
            Line(
                durationLabel(playback.positionMs.coerceAtLeast(0).toULong()) + " / " +
                    durationLabel(playback.durationMs?.toULong()),
                style = LocalType.current.small,
                color = Palette.Text,
            )
        }
    }
}

@Composable
fun PlayButton(playback: Playback?, onClick: () -> Unit) {
    val playing = playback?.playing == true
    IconButton(
        if (playing) Icons.Pause else Icons.Play,
        if (playing) "Pause" else "Play",
        onClick,
        color = Palette.TextBright,
    )
}

@Composable
fun Seeker(playback: Playback, modifier: Modifier = Modifier, onSeek: (Long) -> Unit) {
    val length = playback.durationMs ?: 0L
    var dragged by remember { mutableStateOf<Float?>(null) }
    val shown = if (length > 0) playback.positionMs.toFloat() / length else 0f
    Slider(
        dragged ?: shown,
        "Position",
        { dragged = it },
        modifier,
    ) {
        dragged?.let { onSeek((it * length).toLong()) }
        dragged = null
    }
}
