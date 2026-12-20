package dev.alessiodam.kova.ui

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.durationLabel
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import kotlinx.coroutines.delay

private const val PERIOD_MS = 900
private const val FADED = 0.45f
private const val TURN_MS = 900
private const val FULL_TURN = 360f
private const val SPINNER_STROKE = 0.125f
private const val SPINNER_TRACK = 0.25f
private const val MESSAGE_ROWS = 8
private const val TICK_MS = 1_000L
private const val SHOW_TIME_AFTER_MS = 5_000L
private val BarHeight = 12.dp
private val SpinnerSize = 24.dp
private val LineSpinnerSize = 14.dp
private val Widths = floatArrayOf(0.8f, 0.5f, 0.65f, 0.35f)

@Composable
private fun Modifier.pulsing(): Modifier {
    val transition = rememberInfiniteTransition(label = "waiting")
    val alpha = transition.animateFloat(
        FADED,
        1f,
        infiniteRepeatable(tween(PERIOD_MS), RepeatMode.Reverse),
        label = "alpha",
    )
    return graphicsLayer { this.alpha = alpha.value }
}

@Composable
fun Spinner(modifier: Modifier = Modifier, size: Dp = SpinnerSize) {
    val transition = rememberInfiniteTransition(label = "spinner")
    val angle = transition.animateFloat(
        0f,
        FULL_TURN,
        infiniteRepeatable(tween(TURN_MS, easing = LinearEasing)),
        label = "angle",
    )
    Canvas(
        modifier
            .size(size)
            .graphicsLayer { rotationZ = angle.value }
            .semantics { contentDescription = "Loading" },
    ) {
        val width = this.size.minDimension * SPINNER_STROKE
        val stroke = Stroke(width, cap = StrokeCap.Round)
        val radius = (this.size.minDimension - width) / 2
        drawCircle(Palette.TextSecondary, radius, alpha = SPINNER_TRACK, style = stroke)
        drawArc(
            Palette.TextSecondary,
            startAngle = -90f,
            sweepAngle = 90f,
            useCenter = false,
            topLeft = Offset(width / 2, width / 2),
            size = Size(radius * 2, radius * 2),
            style = stroke,
        )
    }
}

@Composable
fun MessageSkeleton(modifier: Modifier = Modifier) {
    Column(
        modifier
            .fillMaxWidth()
            .pulsing()
            .semantics { contentDescription = "Loading messages" }
            .padding(Sizes.Padding),
        verticalArrangement = Arrangement.spacedBy(Sizes.Padding),
    ) {
        repeat(MESSAGE_ROWS) { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding)) {
                Box(
                    Modifier
                        .size(Sizes.AvatarTimeline)
                        .background(Palette.Field, Shapes.Small),
                )
                Column(verticalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
                    Bar(0.25f)
                    Bar(Widths[row % Widths.size])
                }
            }
        }
    }
}

@Composable
private fun Bar(width: Float) {
    Box(
        Modifier
            .fillMaxWidth(width)
            .height(BarHeight)
            .background(Palette.Field, Shapes.Small),
    )
}

@Immutable
class Running(val label: String, val sinceMs: Long, val cancel: (() -> Unit)?)

val LocalWorking = compositionLocalOf<Running?> { null }

@Composable
fun BoxScope.WorkingLine() {
    val work = LocalWorking.current ?: return
    Row(
        Modifier
            .align(Alignment.TopCenter)
            .statusBarsPadding()
            .clip(Shapes.Small)
            .background(Palette.Surface)
            .padding(horizontal = Sizes.Gap, vertical = Sizes.Gap / 4),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Padding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier.clearAndSetSemantics {
                contentDescription = work.label
                liveRegion = LiveRegionMode.Polite
            },
            horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Spinner(size = LineSpinnerSize)
            Line(work.label, style = LocalType.current.small, color = Palette.TextSecondary)
            Elapsed(work.sinceMs)
        }
        work.cancel?.let {
            TextLink("Cancel", it, Modifier.defaultMinSize(minWidth = Sizes.Row))
        }
    }
}

@Composable
private fun Elapsed(sinceMs: Long) {
    val elapsed by produceState(System.currentTimeMillis() - sinceMs, sinceMs) {
        while (true) {
            value = System.currentTimeMillis() - sinceMs
            delay(TICK_MS)
        }
    }
    if (elapsed >= SHOW_TIME_AFTER_MS) {
        Line(
            durationLabel(elapsed.toULong()),
            style = LocalType.current.small,
            color = Palette.Muted,
        )
    }
}
