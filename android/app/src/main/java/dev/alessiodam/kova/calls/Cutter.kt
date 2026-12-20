package dev.alessiodam.kova.calls

import androidx.compose.foundation.content.consume
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes

private const val FINEST_STEP_MS = 100L
private const val WINDOW_STEP_MS = 5_000L
private const val BAR_SHARE = 0.8f
private val Height = 112.dp
private val OverviewHeight = 36.dp
private val Side = 24.dp
private val BarWidth = 3.dp
private val BarGap = 2.dp
private val SmallestBar = 2.dp
private val GripWidth = 4.dp
private val LineWidth = 2.dp

private class Drag(val onTap: Boolean, val by: (pixels: Float) -> Unit)

@Composable
fun Cutter(peaks: List<Float>, cut: Cut, preview: Int?, onChange: (Cut) -> Unit) {
    val shown by rememberUpdatedState(cut)
    val change by rememberUpdatedState(onChange)
    val played = playedMs(preview)
    Column(verticalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
        if (cut.isLong) {
            Overview(peaks, cut, onChange)
        }
        BoxWithConstraints(
            Modifier
                .fillMaxWidth()
                .height(Height)
                .drags(cut.duration) { x ->
                    val side = Side.toPx()
                    val window = shown.window
                    val perPixel = window.length / (size.width - side * 2).coerceAtLeast(1f)
                    val place = { ms: Long -> side + (ms - window.start) / perPixel }
                    val grip = gripAt(x, place(shown.part.start), place(shown.part.end), Sizes.Row.toPx())
                    val touched = window.start + ((x - side) * perPixel).toLong()
                    val from = grip?.let(shown::at) ?: (touched - shown.part.length / 2)
                    Drag(grip == null) { pixels ->
                        change(shown.drag(grip ?: Grip.Middle, from + (pixels * perPixel).toLong()))
                    }
                }
                .waveform(peaks, cut.duration, cut.window, cut.part) { place ->
                    drawGrip(place(cut.part.start) - GripWidth.toPx())
                    drawGrip(place(cut.part.end))
                    played.value?.let { ms ->
                        val line = LineWidth.toPx()
                        val x = place((cut.part.start + ms).coerceAtMost(cut.part.end))
                        drawRect(Palette.Accent, Offset(x - line / 2, 0f), Size(line, size.height))
                    }
                },
        ) {
            val inner = maxWidth - Side * 2
            Grip.entries.forEach { grip ->
                val part = cut.part
                val middle = if (grip == Grip.Middle) part.start + part.length / 2 else cut.at(grip)
                val share = (middle - cut.window.start).toFloat() / cut.window.length.coerceAtLeast(1)
                Box(
                    Modifier
                        .offset(x = Side + inner * share - Sizes.Row / 2)
                        .width(Sizes.Row)
                        .fillMaxHeight()
                        .adjustable(
                            grip.label,
                            if (grip == Grip.Middle) spanLabel(part) else secondsLabel(cut.at(grip)),
                            cut.at(grip),
                            cut.window,
                            FINEST_STEP_MS,
                        ) { onChange(cut.drag(grip, it)) },
                )
            }
        }
    }
}

@Composable
private fun Overview(peaks: List<Float>, cut: Cut, onChange: (Cut) -> Unit) {
    val shown by rememberUpdatedState(cut)
    val change by rememberUpdatedState(onChange)
    val window = cut.window
    Box(
        Modifier
            .fillMaxWidth()
            .height(Sizes.Row)
            .drags(cut.duration) { x ->
                val side = Side.toPx()
                val perPixel = shown.duration / (size.width - side * 2).coerceAtLeast(1f)
                val touched = ((x - side) * perPixel).toLong()
                val inside = touched in shown.window.start..shown.window.end
                val from = if (inside) shown.window.start else touched - shown.window.length / 2
                Drag(!inside) { pixels -> change(shown.showFrom(from + (pixels * perPixel).toLong())) }
            }
            .adjustable(
                "Visible part of the file",
                spanLabel(window),
                window.start,
                Part(0, cut.duration),
                WINDOW_STEP_MS,
            ) { onChange(cut.showFrom(it)) }
            .padding(vertical = (Sizes.Row - OverviewHeight) / 2)
            .waveform(peaks, cut.duration, Part(0, cut.duration), window),
    )
}

private fun spanLabel(part: Part) = "${secondsLabel(part.start)} to ${secondsLabel(part.end)}"

@Composable
private fun playedMs(preview: Int?): State<Long?> {
    val played = remember { mutableStateOf<Long?>(null) }
    LaunchedEffect(preview) {
        played.value = null
        if (preview != null) {
            val began = withFrameMillis { it }
            while (true) {
                withFrameMillis { played.value = it - began }
            }
        }
    }
    return played
}

private fun Modifier.drags(key: Any, begin: PointerInputScope.(x: Float) -> Drag) =
    systemGestureExclusion().pointerInput(key) {
        awaitEachGesture {
            val down = awaitFirstDown()
            val left = down.position.x
            val drag = begin(left)
            val moved = awaitHorizontalTouchSlopOrCancellation(down.id) { pointer, _ -> pointer.consume() }
            if (moved != null) {
                drag.by(moved.position.x - left)
                horizontalDrag(moved.id) { pointer ->
                    drag.by(pointer.position.x - left)
                    pointer.consume()
                }
            } else if (drag.onTap && currentEvent.changes.none { it.pressed || it.isConsumed }) {
                drag.by(0f)
            }
        }
    }

private fun Modifier.adjustable(
    label: String,
    state: String,
    value: Long,
    range: Part,
    step: Long,
    onMove: (Long) -> Unit,
) = semantics {
    contentDescription = label
    stateDescription = state
    progressBarRangeInfo = ProgressBarRangeInfo(
        value.toFloat(),
        range.start.toFloat()..range.end.toFloat(),
        (range.length / step - 1).toInt().coerceAtLeast(0),
    )
    setProgress {
        onMove(it.toLong())
        true
    }
}

private fun Modifier.waveform(
    peaks: List<Float>,
    duration: Long,
    shown: Part,
    bright: Part,
    over: DrawScope.(place: (Long) -> Float) -> Unit = {},
) = drawWithCache {
    val side = Side.toPx()
    val width = size.width - side * 2
    val step = (BarWidth + BarGap).toPx()
    val levels = bars(peaks, duration, shown, (width / step).toInt().coerceAtLeast(1))
    val place = { ms: Long -> side + (ms - shown.start).toFloat() / shown.length.coerceAtLeast(1) * width }
    val chosen = place(bright.start)..place(bright.end)
    onDrawBehind {
        drawRect(
            Palette.Field,
            Offset(chosen.start, 0f),
            Size(chosen.endInclusive - chosen.start, size.height),
        )
        levels.forEachIndexed { index, level ->
            val height = (level * size.height * BAR_SHARE).coerceAtLeast(SmallestBar.toPx())
            val x = side + index * step
            drawRoundRect(
                if (x + BarWidth.toPx() / 2 in chosen) Palette.Text else Palette.Dim,
                Offset(x, (size.height - height) / 2),
                Size(BarWidth.toPx(), height),
                CornerRadius(BarWidth.toPx() / 2),
            )
        }
        over(place)
    }
}

private fun DrawScope.drawGrip(x: Float) {
    val width = GripWidth.toPx()
    drawRoundRect(
        Palette.TextBright,
        Offset(x, 0f),
        Size(width, size.height),
        CornerRadius(width / 2),
    )
}
