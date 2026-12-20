package dev.alessiodam.kova.compose

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.durationLabel
import dev.alessiodam.kova.device.media.VoiceRecorder
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Line

private val DotSize = 10.dp

@Composable
fun rememberRecording(composer: ComposerModel, onError: (String) -> Unit): () -> Unit {
    val context = LocalContext.current
    val start = {
        val recorder = VoiceRecorder.start(context)
        if (recorder == null) {
            onError("Couldn't start recording. Check your microphone.")
        } else {
            composer.recorder = recorder
        }
    }
    val permission = rememberLauncherForActivityResult(RequestPermission()) { allowed ->
        if (allowed) start() else onError("Kova is not allowed to use the microphone.")
    }
    return {
        val allowed = context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) ==
            PackageManager.PERMISSION_GRANTED
        if (allowed) start() else permission.launch(Manifest.permission.RECORD_AUDIO)
    }
}

@Composable
fun VoiceBar(
    recorder: VoiceRecorder,
    onDiscard: () -> Unit,
    onSend: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val elapsed by recorder.elapsedMs.collectAsState()
    var paused by remember(recorder) { mutableStateOf(false) }
    Row(
        modifier
            .padding(horizontal = Sizes.Gap)
            .padding(bottom = Sizes.Gap)
            .fillMaxWidth()
            .clip(Shapes.Panel)
            .background(Palette.Field),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(Icons.Delete, "Discard", onDiscard, color = Palette.Error)
        Box(
            Modifier
                .padding(horizontal = Sizes.Gap)
                .size(DotSize)
                .background(if (paused) Palette.Dim else Palette.Error, CircleShape),
        )
        Line(
            (if (paused) "Paused " else "Recording ") + durationLabel(elapsed.toULong()),
            Modifier.weight(1f),
            style = LocalType.current.body,
        )
        IconButton(
            if (paused) Icons.Microphone else Icons.Pause,
            if (paused) "Go on recording" else "Pause",
            {
                if (paused) recorder.resume() else recorder.pause()
                paused = !paused
            },
        )
        IconButton(Icons.Send, "Send", onSend, color = Palette.TextBright)
    }
}
