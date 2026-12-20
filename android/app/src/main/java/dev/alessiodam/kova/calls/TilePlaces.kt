package dev.alessiodam.kova.calls

import androidx.compose.animation.core.animate
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import dev.alessiodam.kova.ui.Motion
import dev.alessiodam.kova.ui.moves
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

@Immutable
data class TilePlaces(
    val size: Size,
    val at: Map<String, Rect>,
    val strip: Set<String> = emptySet(),
) {
    val overflow = (strip.maxOfOrNull { at.getValue(it).right } ?: 0f).minus(size.width).coerceAtLeast(0f)
}

fun gridPlaces(keys: List<String>, size: Size, gap: Float): TilePlaces {
    val grid = gridFor(keys.size, size.width, size.height)
    val height = (size.height - gap * (grid.rows - 1)) / grid.rows
    val at = keys.chunked(grid.columns).flatMapIndexed { row, line ->
        val width = (size.width - gap * (line.size - 1)) / line.size
        line.mapIndexed { column, key ->
            key to Rect(Offset(column * (width + gap), row * (height + gap)), Size(width, height))
        }
    }
    return TilePlaces(size, at.toMap())
}

fun focusedPlaces(main: String, strip: List<String>, size: Size, tile: Size, gap: Float): TilePlaces {
    val below = if (strip.isEmpty()) 0f else tile.height + gap
    val at = strip.mapIndexed { index, key ->
        key to Rect(Offset(index * (tile.width + gap), size.height - tile.height), tile)
    }
    val rest = Rect(Offset.Zero, Size(size.width, (size.height - below).coerceAtLeast(0f)))
    return TilePlaces(size, at.toMap() + (main to rest), strip.toSet())
}

class Spot(val rect: Rect, val alpha: Float)

@Stable
class TileGlide(private val scope: CoroutineScope) {
    private var from = emptyMap<String, Spot>()
    private var to: TilePlaces? = null
    private var share by mutableFloatStateOf(1f)
    private var gliding: Job? = null
    var scrolled by mutableFloatStateOf(0f)
        private set

    fun scroll(pixels: Float): Float {
        val before = scrolled
        scrolled = (before - pixels).coerceIn(0f, to?.overflow ?: 0f)
        return before - scrolled
    }

    fun aim(next: TilePlaces) {
        val before = to
        if (next === before) {
            return
        }
        val glides = before != null && before.size == next.size &&
            before.at.keys != next.at.keys && scope.coroutineContext.moves
        from = if (glides) before.at.keys.associateWith(::spot) else emptyMap()
        to = next
        scrolled = scrolled.coerceAtMost(next.overflow)
        gliding?.cancel()
        share = if (glides) 0f else 1f
        if (glides) {
            gliding = scope.launch {
                animate(0f, 1f, animationSpec = Motion.quick(Motion.TILE_MS)) { value, _ -> share = value }
            }
        }
    }

    fun spot(key: String): Spot {
        val places = checkNotNull(to) { "places are set before tiles are laid out" }
        val fixed = places.at.getValue(key)
        val end = if (key in places.strip) fixed.translate(-scrolled, 0f) else fixed
        val start = from[key]
        return when {
            share == 1f -> Spot(end, 1f)
            start == null -> Spot(end, share)
            else -> Spot(lerp(start.rect, end, share), start.alpha + (1f - start.alpha) * share)
        }
    }
}
