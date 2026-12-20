package dev.alessiodam.kova.ui

import androidx.activity.compose.BackHandler
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import kotlin.math.roundToInt
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

private val WideFrom = 720.dp
private val ListWidth = 340.dp
private val SideFrom = 840.dp
private const val BACK_PULL = 0.2f
private const val DIMMED = 0.5f

@Composable
fun Panes(
    open: Boolean,
    onClose: () -> Unit,
    below: @Composable () -> Unit,
    empty: @Composable () -> Unit,
    above: @Composable () -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        if (maxWidth >= WideFrom) {
            Row(Modifier.fillMaxSize()) {
                Box(Modifier.width(ListWidth)) { below() }
                Box(Modifier.weight(1f)) { if (open) above() else empty() }
            }
        } else {
            SlidingPane(open, onClose, below, above)
        }
    }
}

@Composable
fun SidePane(
    open: Boolean,
    onClose: () -> Unit,
    below: @Composable () -> Unit,
    side: @Composable () -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        if (maxWidth < SideFrom) {
            SlidingPane(open, onClose, below, side)
            return@BoxWithConstraints
        }
        BackHandler(open, onClose)
        Row(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f)) { below() }
            if (open) {
                Box(Modifier.width(Sizes.SidePane)) { side() }
            }
        }
    }
}

@Composable
fun SlidingPane(
    open: Boolean,
    onClose: () -> Unit,
    below: @Composable () -> Unit,
    above: @Composable () -> Unit,
) {
    val close by rememberUpdatedState(onClose)
    val slide = remember { Slide(if (open) 0f else 1f) }
    var shown by remember { mutableStateOf(open) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(open) {
        if (open) {
            shown = true
        }
        slide.to(if (open) 0f else 1f)
        shown = open
    }
    PredictiveBackHandler(enabled = open) { progress ->
        try {
            progress.collect { event -> slide.pull(event.progress * BACK_PULL) }
            close()
        } catch (_: CancellationException) {
            scope.launch { slide.to(0f) }
        }
    }
    val covered by remember { derivedStateOf { slide.away == 0f } }
    var width by remember { mutableIntStateOf(1) }
    Box(
        Modifier
            .fillMaxSize()
            .onSizeChanged { width = it.width.coerceAtLeast(1) },
    ) {
        if (!shown || !covered) {
            Box(
                Modifier.drawWithContent {
                    drawContent()
                    drawRect(Palette.Background, alpha = (1f - slide.away) * DIMMED)
                },
            ) { below() }
        }
        if (shown) {
            Box(
                Modifier
                    .fillMaxSize()
                    .offset { IntOffset((slide.away * width).roundToInt(), 0) }
                    .draggable(
                        rememberDraggableState { pixels -> slide.drag(pixels / width) },
                        Orientation.Horizontal,
                        onDragStopped = { velocity ->
                            if (slide.leaves(velocity)) {
                                close()
                            } else {
                                scope.launch { slide.to(0f) }
                            }
                        },
                    ),
            ) { above() }
        }
    }
}
