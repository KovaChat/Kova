package dev.alessiodam.kova.calls

import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ScrollAxisRange
import androidx.compose.ui.semantics.horizontalScrollAxisRange
import androidx.compose.ui.semantics.scrollBy
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Sizes
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

private val StripHeight = 112.dp
private const val STRIP_SHAPE = 3f / 4f

@Composable
fun TileStage(
    tiles: List<Tile>,
    main: String?,
    strip: Boolean,
    modifier: Modifier,
    content: @Composable (tile: Tile, large: Boolean) -> Unit,
) = BoxWithConstraints(modifier) {
    val density = LocalDensity.current
    val size = Size(constraints.maxWidth.toFloat(), constraints.maxHeight.toFloat())
    val keys = tiles.map { it.key }
    val places = remember(keys, main, strip, size, density) {
        with(density) {
            val gap = Sizes.Gap.toPx()
            if (main == null) {
                gridPlaces(keys, size, gap)
            } else {
                val small = Size(StripHeight.toPx() * STRIP_SHAPE, StripHeight.toPx())
                focusedPlaces(main, if (strip) keys - main else emptyList(), size, small, gap)
            }
        }
    }
    val scope = rememberCoroutineScope()
    val glide = remember { TileGlide(scope) }
    val scroll = rememberScrollableState(glide::scroll)
    val scrolls = places.overflow > 0f
    val shown = tiles.filter { it.key in places.at }
    Layout(
        {
            shown.forEach { tile ->
                key(tile.key) {
                    content(tile, with(density) { places.at.getValue(tile.key).height.toDp() } >= LargeFrom)
                }
            }
        },
        Modifier
            .clipToBounds()
            .scrollable(scroll, Orientation.Horizontal, enabled = scrolls)
            .semantics {
                if (scrolls) {
                    horizontalScrollAxisRange = ScrollAxisRange({ glide.scrolled }, { places.overflow })
                    scrollBy { x, _ ->
                        scope.launch { scroll.scrollBy(-x) }
                        true
                    }
                }
            },
    ) { measurables, stage ->
        glide.aim(places)
        val placed = measurables.mapIndexed { index, measurable ->
            val spot = glide.spot(shown[index].key)
            val width = spot.rect.width.roundToInt().coerceAtLeast(0)
            val height = spot.rect.height.roundToInt().coerceAtLeast(0)
            measurable.measure(Constraints.fixed(width, height)) to spot
        }
        layout(stage.maxWidth, stage.maxHeight) {
            placed.forEach { (tile, spot) ->
                tile.placeWithLayer(spot.rect.left.roundToInt(), spot.rect.top.roundToInt()) {
                    alpha = spot.alpha
                }
            }
        }
    }
}
