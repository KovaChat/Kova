package dev.alessiodam.kova.calls

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import dev.alessiodam.kova.device.calls.VideoView
import dev.alessiodam.kova.state.shownName
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Line

private val Ring = 2.dp
private val StateIcon = 14.dp
val LargeFrom = 160.dp
private val LargeAvatar = 96.dp
private val Inset = 6.dp

@Composable
fun CallTile(
    tile: Tile,
    mirrored: Boolean,
    large: Boolean,
    modifier: Modifier,
    onSound: (() -> Unit)? = null,
    onClick: () -> Unit,
) {
    val sound = onSound.takeIf { !tile.own }
    val call = LocalCall.current
    val person = call?.volumes?.of(tile.userId)
    val speaking = tile.voice?.speaking == true
    Box(
        modifier
            .clip(Shapes.Panel)
            .background(Palette.Surface)
            .border(Ring, if (speaking) Palette.Live else Palette.Surface, Shapes.Panel)
            .combinedClickable(
                onLongClickLabel = "Volume",
                onLongClick = sound,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (tile.screen && tile.feed == null) {
            if (call != null) {
                Button("Watch stream", { call.watch(tile.device, true) }, kind = ButtonKind.Primary)
            }
        } else if (tile.feed == null) {
            Avatar(tile.userId, tile.avatar, if (large) LargeAvatar else Sizes.AvatarTimeline)
        } else {
            key(tile.feed, mirrored) {
                AndroidView(
                    { VideoView(it, tile.feed, mirrored) },
                    Modifier
                        .fillMaxSize()
                        .padding(Ring),
                )
            }
        }
        if (tile.screen) {
            Box(Modifier.align(Alignment.TopStart).padding(Inset)) {
                Line(
                    "LIVE",
                    Modifier.background(Palette.Background, Shapes.Small).padding(horizontal = Inset),
                    style = LocalType.current.small,
                    color = Palette.Live,
                )
            }
            if (sound != null && tile.feed != null) {
                val silent = person?.stream == 0u || person?.muted == true
                Row(Modifier.align(Alignment.TopEnd)) {
                    IconButton(
                        if (silent) Icons.VolumeOff else Icons.Volume,
                        "Stream volume",
                        sound,
                        color = if (silent) Palette.Error else Palette.Text,
                    )
                    IconButton(
                        Icons.Close,
                        "Stop watching",
                        { call?.watch(tile.device, false) },
                        color = Palette.Text,
                    )
                }
            }
        }
        tile.voice?.sound?.let { PlayedSound(it, Modifier.align(Alignment.TopStart)) }
        Row(
            Modifier
                .align(Alignment.BottomStart)
                .padding(Inset)
                .background(Palette.Background, Shapes.Small)
                .padding(horizontal = Inset, vertical = Inset / 3),
            horizontalArrangement = Arrangement.spacedBy(Inset),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (tile.screen) {
                Glyph(Icons.ScreenShare, size = StateIcon, label = "Screen")
            }
            Line(
                shownName(tile.userId, tile.name),
                Modifier.weight(1f, fill = false),
                style = LocalType.current.small,
                color = Palette.Text,
            )
            if (!tile.screen && person?.muted == true) SilencedMark()
            tile.voice?.let { VoiceMarks(it) }
        }
    }
}

@Composable
private fun PlayedSound(sound: String, modifier: Modifier) = Row(
    modifier
        .padding(Inset)
        .background(Palette.Background, Shapes.Small)
        .padding(horizontal = Inset, vertical = Inset / 3),
    horizontalArrangement = Arrangement.spacedBy(Inset),
    verticalAlignment = Alignment.CenterVertically,
) {
    Glyph(Icons.Music, size = StateIcon, label = "Plays a sound")
    if (isPicture(sound)) {
        SoundSymbol(sound, StateIcon)
    } else {
        Line(sound, style = LocalType.current.small, color = Palette.Text)
    }
}

@Composable
fun SilencedMark() =
    Glyph(Icons.VolumeOff, size = StateIcon, color = Palette.Error, label = "Muted for you")

@Composable
fun VoiceMarks(voice: Voice) {
    if (voice.screenShare) {
        Glyph(Icons.ScreenShare, size = StateIcon, color = Palette.Muted, label = "Shares a screen")
    }
    if (voice.camera) {
        Glyph(Icons.Video, size = StateIcon, color = Palette.Muted, label = "Camera on")
    }
    if (voice.deafened) {
        Glyph(Icons.HeadphonesOff, size = StateIcon, color = Palette.Error, label = "Deafened")
    } else if (voice.muted) {
        Glyph(Icons.MicrophoneOff, size = StateIcon, color = Palette.Error, label = "Muted")
    }
}
