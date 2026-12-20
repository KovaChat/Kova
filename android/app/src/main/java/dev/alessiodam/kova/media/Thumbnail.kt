package dev.alessiodam.kova.media

import android.graphics.drawable.Drawable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.unit.toSize

@Stable
class Thumbnail {
    var drawable: Drawable? = null
    var place: LayoutCoordinates? = null
    var away by mutableStateOf(false)

    val bounds get() = shownPlace()?.let { Rect(it.positionInWindow(), it.size.toSize()) }
    val visible get() = shownPlace()?.boundsInWindow()

    private fun shownPlace() = place?.takeIf { it.isAttached && !it.boundsInWindow().isEmpty }
}

@Composable
fun rememberThumbnail(key: String): Thumbnail {
    val thumbnail = remember(key) { Thumbnail() }
    DisposableEffect(thumbnail) { onDispose { thumbnail.place = null } }
    return thumbnail
}

fun Modifier.flownFrom(thumbnail: Thumbnail) = onPlaced { thumbnail.place = it }
    .drawWithContent { if (!thumbnail.away) drawContent() }
