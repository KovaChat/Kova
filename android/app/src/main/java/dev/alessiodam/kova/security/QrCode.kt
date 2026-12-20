package dev.alessiodam.kova.security

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import dev.alessiodam.kova.core.QrImage
import dev.alessiodam.kova.device.CodeScanner
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Note

private val CodeSize = 280.dp

@Composable
fun QrCode(image: QrImage, modifier: Modifier = Modifier) {
    val width = image.width.toInt().coerceAtLeast(1)
    Canvas(
        modifier
            .widthIn(max = CodeSize)
            .fillMaxWidth()
            .aspectRatio(1f)
            .background(Palette.TextBright, Shapes.Small)
            .padding(Sizes.Padding)
            .semantics { contentDescription = "QR code" },
    ) {
        val cell = size.width / width
        image.dark.forEachIndexed { index, dark ->
            if (dark) {
                drawRect(
                    Palette.Background,
                    Offset(index % width * cell, index / width * cell),
                    Size(cell + 1f, cell + 1f),
                )
            }
        }
    }
}

@Composable
fun Scanner(onFound: (ByteArray) -> Unit, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    var allowed by remember {
        mutableStateOf(
            context.checkSelfPermission(Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    var problem by remember { mutableStateOf<String?>(null) }
    var done by remember { mutableStateOf(false) }
    val ask = rememberLauncherForActivityResult(RequestPermission()) {
        allowed = it
        if (!it) {
            problem = "Kova is not allowed to use the camera."
        }
    }
    LaunchedEffect(Unit) {
        if (!allowed) {
            ask.launch(Manifest.permission.CAMERA)
        }
    }
    problem?.let { Note(it, color = Palette.Error) }
    if (allowed && problem == null) {
        AndroidView(
            { view ->
                CodeScanner(
                    view,
                    { code ->
                        if (!done) {
                            done = true
                            onFound(code)
                        }
                    },
                    { problem = "Couldn't open the camera. Another app may be using it." },
                )
            },
            modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .clip(Shapes.Small),
        )
    }
}
