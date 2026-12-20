package dev.alessiodam.kova.settings

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import dev.alessiodam.kova.core.Crop
import dev.alessiodam.kova.core.PictureSlot
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Text
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.max
import kotlin.math.roundToInt

private const val DISPLAY_SIDE = 2048
private const val MAX_ZOOM = 5f
private const val BANNER_RATIO = 3f

class Placed(val scale: Float, val left: Float, val top: Float, val crop: Crop)

fun placeCrop(
    frame: Pair<Float, Float>,
    picture: Pair<Float, Float>,
    zoom: Float,
    centerX: Float,
    centerY: Float,
): Placed {
    val (frameWidth, frameHeight) = frame
    val (width, height) = picture
    val scale = max(frameWidth / width, frameHeight / height) * zoom
    val seenWidth = frameWidth / scale
    val seenHeight = frameHeight / scale
    fun start(center: Float, seen: Float, total: Float) =
        (center * total - seen / 2).coerceIn(0f, (total - seen).coerceAtLeast(0f))
    val x = start(centerX, seenWidth, width)
    val y = start(centerY, seenHeight, height)
    return Placed(scale, x, y, Crop(x / width, y / height, seenWidth / width, seenHeight / height))
}

@Composable
fun Cropper(slot: PictureSlot, path: String, onDone: (Crop) -> Unit, onFailed: () -> Unit, onCancel: () -> Unit) {
    var bitmap by remember(path) { mutableStateOf<Bitmap?>(null) }
    LaunchedEffect(path) {
        val decoded = withContext(Dispatchers.IO) { decode(path) }
        if (decoded == null) onFailed() else bitmap = decoded
    }
    var zoom by remember { mutableFloatStateOf(1f) }
    var centerX by remember { mutableFloatStateOf(0.5f) }
    var centerY by remember { mutableFloatStateOf(0.5f) }
    val title = if (slot == PictureSlot.AVATAR) "Crop your picture" else "Crop your banner"
    Dialog(onCancel, DialogProperties(usePlatformDefaultWidth = false)) {
        Column(
            Modifier
                .fillMaxSize()
                .background(Palette.Background)
                .safeDrawingPadding()
                .padding(Sizes.Padding),
            verticalArrangement = Arrangement.spacedBy(Sizes.Padding),
        ) {
            Text(title, style = LocalType.current.title)
            Text("Drag to move it, pinch to zoom.", style = LocalType.current.label, color = Palette.Muted)
            BoxWithConstraints(
                Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                val density = LocalDensity.current
                val frame = Modifier
                    .fillMaxWidth()
                    .aspectRatio(if (slot == PictureSlot.AVATAR) 1f else BANNER_RATIO)
                    .clipToBounds()
                    .background(Palette.Field, Shapes.Panel)
                Box(frame) {
                    val shown = bitmap ?: return@Box
                    val picture = shown.width.toFloat() to shown.height.toFloat()
                    BoxWithConstraints(
                        Modifier
                            .fillMaxSize()
                            .pointerInput(shown) {
                                detectTransformGestures { _, pan, gesture, _ ->
                                    val size = this.size.width.toFloat() to this.size.height.toFloat()
                                    zoom = (zoom * gesture).coerceIn(1f, MAX_ZOOM)
                                    val placed = placeCrop(size, picture, zoom, centerX, centerY)
                                    val moved = placeCrop(
                                        size,
                                        picture,
                                        zoom,
                                        centerX - pan.x / placed.scale / picture.first,
                                        centerY - pan.y / placed.scale / picture.second,
                                    ).crop
                                    centerX = moved.x + moved.width / 2
                                    centerY = moved.y + moved.height / 2
                                }
                            },
                    ) {
                        val size = constraints.maxWidth.toFloat() to constraints.maxHeight.toFloat()
                        val placed = placeCrop(size, picture, zoom, centerX, centerY)
                        with(density) {
                            Image(
                                shown.asImageBitmap(),
                                null,
                                Modifier
                                    .requiredSize(
                                        (picture.first * placed.scale).toDp(),
                                        (picture.second * placed.scale).toDp(),
                                    )
                                    .align(Alignment.TopStart)
                                    .offset {
                                        val width = picture.first * placed.scale
                                        val height = picture.second * placed.scale
                                        IntOffset(
                                            ((width - size.first) / 2 - placed.left * placed.scale).roundToInt(),
                                            ((height - size.second) / 2 - placed.top * placed.scale).roundToInt(),
                                        )
                                    },
                                contentScale = ContentScale.FillBounds,
                            )
                        }
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap, Alignment.End), modifier = Modifier.fillMaxWidth()) {
                Button("Cancel", onCancel, kind = ButtonKind.Quiet)
                Button("Save", {
                    bitmap?.let { shown ->
                        val picture = shown.width.toFloat() to shown.height.toFloat()
                        val frameRatio = if (slot == PictureSlot.AVATAR) 1f else BANNER_RATIO
                        onDone(placeCrop(frameRatio to 1f, picture, zoom, centerX, centerY).crop)
                    }
                }, kind = ButtonKind.Primary, enabled = bitmap != null)
            }
        }
    }
}

private fun decode(path: String): Bitmap? = runCatching {
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(File(path))) { decoder, info, _ ->
        val longest = max(info.size.width, info.size.height)
        if (longest > DISPLAY_SIDE) {
            val scale = DISPLAY_SIDE.toFloat() / longest
            decoder.setTargetSize((info.size.width * scale).roundToInt(), (info.size.height * scale).roundToInt())
        }
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
    }
}.getOrNull()
