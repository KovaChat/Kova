package dev.alessiodam.kova.ui

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.SemanticsPropertyReceiver
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes

private val SwitchWidth = 44.dp
private val SwitchHeight = 24.dp
private val Knob = 18.dp
private val KnobGap = 3.dp
private val Ring = 20.dp
private val Dot = 10.dp
private val Track = 4.dp
private val Thumb = 16.dp

@Composable
fun SwitchMark(on: Boolean) {
    val position by animateDpAsState(
        if (on) SwitchWidth - Knob - KnobGap else KnobGap,
        label = "switch",
    )
    Box(
        Modifier
            .size(SwitchWidth, SwitchHeight)
            .clip(CircleShape)
            .background(if (on) Palette.Accent else Palette.Selected),
        contentAlignment = Alignment.CenterStart,
    ) {
        Box(
            Modifier
                .offset { IntOffset(position.roundToPx(), 0) }
                .size(Knob)
                .clip(CircleShape)
                .background(if (on) Palette.OnAccent else Palette.TextSecondary),
        )
    }
}

@Composable
fun RadioMark(selected: Boolean) {
    Box(
        Modifier
            .size(Ring)
            .border(Sizes.Line * 2, if (selected) Palette.Accent else Palette.Dim, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (selected) {
            Box(
                Modifier
                    .size(Dot)
                    .background(Palette.Accent, CircleShape),
            )
        }
    }
}

@Composable
fun CheckMark(checked: Boolean) {
    Glyph(
        if (checked) Icons.CheckboxChecked else Icons.Checkbox,
        color = if (checked) Palette.Accent else Palette.Dim,
    )
}

fun SemanticsPropertyReceiver.position(label: String, value: Float, onMove: (Float) -> Unit) {
    contentDescription = label
    progressBarRangeInfo = ProgressBarRangeInfo(value, 0f..1f)
    setProgress { target ->
        onMove(target.coerceIn(0f, 1f))
        true
    }
}

@Composable
fun Slider(
    value: Float,
    label: String,
    onChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    onSettled: () -> Unit = {},
) {
    val change by rememberUpdatedState(onChange)
    val settled by rememberUpdatedState(onSettled)
    Box(
        modifier
            .fillMaxWidth()
            .height(Sizes.Row)
            .semantics {
                position(label, value) {
                    change(it)
                    settled()
                }
            }
            .pointerInput(Unit) {
                detectTapGestures { position ->
                    change((position.x / size.width).coerceIn(0f, 1f))
                    settled()
                }
            }
            .pointerInput(Unit) {
                detectHorizontalDragGestures(
                    onDragEnd = { settled() },
                    onDragCancel = { settled() },
                ) { pointer, _ ->
                    pointer.consume()
                    change((pointer.position.x / size.width).coerceIn(0f, 1f))
                }
            },
        contentAlignment = Alignment.CenterStart,
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(Track)
                .background(Palette.Selected, Shapes.Small),
        )
        Box(
            Modifier
                .fillMaxWidth(value.coerceIn(0f, 1f))
                .padding(end = Thumb / 2)
                .height(Track)
                .background(Palette.TextSecondary, Shapes.Small),
        )
        Box(
            Modifier.fillMaxWidth(value.coerceIn(0f, 1f)),
            contentAlignment = Alignment.CenterEnd,
        ) {
            Box(
                Modifier
                    .size(Thumb)
                    .background(Palette.Text, Shapes.Small),
            )
        }
    }
}
