package dev.alessiodam.kova.chat

import androidx.compose.animation.core.animate
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.systemGestures
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerId
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Motion
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private val ReplyAfter = 56.dp
private val TallRow = 360.dp
private const val RESISTANCE = 0.25f
private const val CLEARLY_SIDEWAYS = 1.5f
private const val ARROW_STARTS = 0.85f

fun pulled(finger: Float, replyAfter: Float) = if (finger <= replyAfter) {
    finger.coerceAtLeast(0f)
} else {
    replyAfter + (finger - replyAfter) * RESISTANCE
}

fun startsReply(moved: Offset, slop: Float): Boolean? =
    if (moved.getDistance() < slop) null else -moved.x >= abs(moved.y) * CLEARLY_SIDEWAYS

class SwipeArea(
    val arrow: TextLayoutResult,
    val haptics: HapticFeedback,
    private val scrolling: () -> Boolean,
    private val backEdge: () -> Int,
) {
    var place: LayoutCoordinates? = null

    fun startsAt(x: Float): Boolean {
        val left = place?.takeIf { it.isAttached }?.positionInWindow()?.x ?: return false
        return !scrolling() && left + x < backEdge()
    }
}

@Composable
fun rememberSwipeArea(scrolling: () -> Boolean): SwipeArea {
    val type = LocalType.current
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val window = LocalWindowInfo.current
    val haptics = LocalHapticFeedback.current
    val gestures = WindowInsets.systemGestures
    val measurer = rememberTextMeasurer()
    return remember(density, direction, window, haptics, gestures) {
        val size = with(density) { Sizes.Icon.toSp() }
        SwipeArea(
            measurer.measure(Icons.Reply.glyph, type.body.copy(fontFamily = type.icons, fontSize = size)),
            haptics,
            scrolling,
        ) { window.containerSize.width - gestures.getRight(density, direction) }
    }
}

@Stable
private class Pull(private val scope: CoroutineScope) {
    var distance by mutableFloatStateOf(0f)
        private set
    var arrow by mutableFloatStateOf(1f)
        private set
    var height = 0f
    private var returning: Job? = null

    fun to(finger: Float, replyAfter: Float, haptics: HapticFeedback) {
        returning?.cancel()
        val before = distance
        distance = pulled(finger, replyAfter)
        if (before < replyAfter && distance >= replyAfter) {
            haptics.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
            scope.launch {
                animate(ARROW_STARTS, 1f, animationSpec = Motion.quick(Motion.ARM_MS)) { value, _ ->
                    arrow = value
                }
            }
        }
    }

    fun back() {
        returning = scope.launch {
            animate(distance, 0f, animationSpec = Motion.quick(Motion.RETURN_MS)) { value, _ ->
                distance = value
            }
        }
    }
}

@Composable
fun Modifier.swipeToReply(area: SwipeArea, gapAbove: Dp, onReply: (from: Offset?) -> Unit): Modifier {
    val scope = rememberCoroutineScope()
    val pull = remember { Pull(scope) }
    val reply by rememberUpdatedState(onReply)
    return semantics {
        customActions = listOf(
            CustomAccessibilityAction(MessageAction.Reply.label) {
                reply(null)
                true
            },
        )
    }
        .pointerInput(area) {
            val replyAfter = ReplyAfter.toPx()
            awaitEachGesture {
                val (finger, from) = awaitSwipe(area) ?: return@awaitEachGesture
                pull.height = from.y
                val start = pull.distance.coerceAtMost(replyAfter)
                var counts = false
                try {
                    val released = follow(finger) { x ->
                        pull.to(start + from.x - x, replyAfter, area.haptics)
                    }
                    counts = released && pull.distance >= replyAfter
                } finally {
                    pull.back()
                }
                if (counts) {
                    reply(from)
                }
            }
        }
        .drawWithContent { drawPulled(pull, area.arrow, gapAbove.toPx()) }
}

private suspend fun AwaitPointerEventScope.awaitSwipe(area: SwipeArea): Pair<PointerId, Offset>? {
    val down = awaitFirstDown(requireUnconsumed = false)
    if (!area.startsAt(down.position.x)) {
        return null
    }
    while (true) {
        val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id }
        if (change == null || change.isConsumed || !change.pressed) {
            return null
        }
        val starts = startsReply(change.position - down.position, viewConfiguration.touchSlop)
        if (starts == true) {
            change.consume()
            return down.id to change.position
        }
        if (starts == false) {
            return null
        }
    }
}

private suspend fun AwaitPointerEventScope.follow(finger: PointerId, onMove: (Float) -> Unit): Boolean {
    while (true) {
        val change = awaitPointerEvent().changes.firstOrNull { it.id == finger }
        if (change == null || change.isConsumed) {
            return false
        }
        change.consume()
        if (!change.pressed) {
            return true
        }
        onMove(change.position.x)
    }
}

private fun ContentDrawScope.drawPulled(pull: Pull, glyph: TextLayoutResult, above: Float) {
    val distance = pull.distance
    if (distance == 0f) {
        drawContent()
        return
    }
    clipRect { translate(left = -distance) { this@drawPulled.drawContent() } }
    val half = Offset(glyph.size.width / 2f, glyph.size.height / 2f)
    val middle = Offset(
        size.width - Sizes.Padding.toPx() - half.x,
        if (size.height > TallRow.toPx()) pull.height else (size.height + above) / 2,
    )
    clipRect(left = size.width - distance) {
        scale(pull.arrow, middle) {
            val color = if (distance >= ReplyAfter.toPx()) Palette.Accent else Palette.Muted
            drawText(glyph, color, middle - half)
        }
    }
}
