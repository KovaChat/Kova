package dev.alessiodam.kova.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import kotlinx.coroutines.delay

private const val LIFETIME_MS = 5_000L
private val ToastWidth = 480.dp

data class Toast(val text: String, val error: Boolean, val id: Long)

@Stable
class Toasts {
    var shown by mutableStateOf<Toast?>(null)
        private set
    private var next = 0L

    fun info(text: String) = show(text, false)

    fun error(text: String) = show(text, true)

    fun close() {
        shown = null
    }

    private fun show(text: String, error: Boolean) {
        next += 1
        shown = Toast(text, error, next)
    }
}

@Composable
fun ToastHost(toasts: Toasts, modifier: Modifier = Modifier) {
    val toast = toasts.shown
    val last = remember { arrayOfNulls<Toast>(1) }
    toast?.let { last[0] = it }
    LaunchedEffect(toast) {
        if (toast != null) {
            delay(LIFETIME_MS)
            toasts.close()
        }
    }
    AnimatedVisibility(toast != null, modifier, enter = fadeIn(), exit = fadeOut()) {
        last[0]?.let { ToastCard(it, toasts::close) }
    }
}

@Composable
private fun ToastCard(toast: Toast, onClose: () -> Unit) {
    Row(
        Modifier
            .padding(Sizes.Padding)
            .widthIn(max = ToastWidth)
            .clip(Shapes.Panel)
            .background(Palette.Surface)
            .border(Sizes.Line, Palette.PopoverLine, Shapes.Panel)
            .clickable(onClickLabel = "Dismiss", onClick = onClose)
            .semantics { liveRegion = LiveRegionMode.Polite }
            .padding(Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
    ) {
        Glyph(
            if (toast.error) Icons.Alert else Icons.Check,
            color = if (toast.error) Palette.Error else Palette.TextSecondary,
        )
        Text(
            toast.text,
            Modifier.weight(1f, fill = false),
            style = LocalType.current.label,
            color = Palette.Text,
        )
    }
}
