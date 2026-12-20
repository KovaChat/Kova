package dev.alessiodam.kova.media

import androidx.compose.animation.core.Animatable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.unit.toSize
import dev.alessiodam.kova.ui.Motion
import dev.alessiodam.kova.ui.moves
import kotlinx.coroutines.currentCoroutineContext

data class Crop(val scale: Float, val part: Rect)

fun cropped(picture: Size, frame: Size): Crop {
    val scale = maxOf(frame.width / picture.width, frame.height / picture.height)
    return Crop(scale, Rect(Offset.Zero, picture).center.let { Rect(it - frame.half / scale, frame / scale) })
}

private val Size.half get() = Offset(width / 2, height / 2)

@Stable
class Flight(val from: Thumbnail?, flies: Boolean) {
    private val flown = Animatable(if (flies) 0f else 1f)
    val share get() = flown.value
    var closing by mutableStateOf(false)
        private set

    suspend fun open() {
        from?.away = true
        flown.animateTo(1f, Motion.quick(Motion.OPEN_MS))
    }

    suspend fun close() {
        closing = true
        if (from?.bounds != null && currentCoroutineContext().moves) {
            flown.animateTo(0f, Motion.quick(Motion.CLOSE_MS))
        }
    }

    fun ended() {
        from?.away = false
    }
}

fun Modifier.flying(flight: Flight, zoom: () -> Float, shift: () -> Offset): Modifier {
    var place: LayoutCoordinates? = null
    return onPlaced { place = it }
        .drawWithContent {
            val own = place ?: return@drawWithContent
            val here = Rect(own.positionInWindow(), size)
            val end = Rect(here.center + shift() - size.half * zoom(), size * zoom())
            val start = flight.from?.bounds
            val frame = if (start == null) end else lerp(start, end, flight.share)
            val (scale, part) = cropped(size, frame.size)
            val screen = Rect(Offset.Zero, own.findRootCoordinates().size.toSize())
            val visible = flight.from?.visible?.takeIf { flight.share < 1f }
            val window = visible?.let { lerp(it, screen, flight.share) }
            val moved = frame.center - here.center
            withTransform({
                window?.translate(-here.topLeft)
                    ?.let { clipRect(it.left, it.top, it.right, it.bottom) }
                translate(moved.x, moved.y)
                scale(scale, scale, size.half)
                clipRect(part.left, part.top, part.right, part.bottom)
            }) { this@drawWithContent.drawContent() }
        }
        .graphicsLayer()
}
