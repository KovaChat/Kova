package dev.alessiodam.kith.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.alessiodam.kith.theme.Icon
import dev.alessiodam.kith.theme.LocalType
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Shapes
import dev.alessiodam.kith.theme.Sizes

const val DISABLED_ALPHA = 0.4f
private val MinWidth = 72.dp

enum class ButtonKind(val background: Color, val text: Color) {
    Primary(Palette.Accent, Palette.OnAccent),
    Plain(Palette.Selected, Palette.Text),
    Danger(Palette.Selected, Palette.Error),
    Quiet(Color.Transparent, Palette.Text),
    Banner(Palette.Background, Palette.TextBright),
}

@Composable
fun Button(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: ButtonKind = ButtonKind.Plain,
    icon: Icon? = null,
    enabled: Boolean = true,
    leading: (@Composable () -> Unit)? = null,
) {
    val muted = !enabled && kind == ButtonKind.Primary
    val color = if (muted) Palette.Muted else kind.text
    Row(
        modifier
            .defaultMinSize(minWidth = MinWidth, minHeight = Sizes.Row)
            .alpha(if (enabled || muted) 1f else DISABLED_ALPHA)
            .clip(Shapes.Small)
            .background(if (muted) Palette.Field else kind.background)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = Sizes.Padding, vertical = Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        leading?.invoke()
        icon?.let { Glyph(it, color = color) }
        Line(
            label,
            style = LocalType.current.body.copy(fontWeight = FontWeight.Medium),
            color = color,
        )
    }
}

@Composable
fun IconButton(
    icon: Icon,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    color: Color = Palette.TextSecondary,
    selected: Boolean = false,
    enabled: Boolean = true,
    onLongClick: (() -> Unit)? = null,
) {
    Box(
        modifier
            .size(Sizes.Row)
            .alpha(if (enabled) 1f else DISABLED_ALPHA)
            .clip(Shapes.Small)
            .background(if (selected) Palette.Selected else Color.Transparent)
            .combinedClickable(
                enabled = enabled,
                role = Role.Button,
                onLongClick = onLongClick,
                onClick = onClick,
            )
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Glyph(icon, color = if (selected) Palette.TextBright else color)
    }
}

@Composable
fun TextLink(label: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Box(
        modifier
            .defaultMinSize(minHeight = Sizes.Row)
            .clip(Shapes.Small)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(vertical = Sizes.Gap / 2),
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(label, style = LocalType.current.link)
    }
}
