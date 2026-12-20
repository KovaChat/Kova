package dev.alessiodam.kova.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes

private val DotSize = 10.dp
private val TabLine = 2.dp

@Composable
fun ListRow(
    title: String,
    modifier: Modifier = Modifier,
    detail: String? = null,
    detailLines: Int = Int.MAX_VALUE,
    titleLines: Int = if (detail == null) 2 else 1,
    color: Color = Palette.Text,
    selected: Boolean = false,
    enabled: Boolean = true,
    onLongClick: (() -> Unit)? = null,
    onClick: (() -> Unit)? = null,
    leading: (@Composable () -> Unit)? = null,
    trailing: @Composable RowScope.() -> Unit = {},
) {
    val press = if (onClick == null) {
        Modifier
    } else {
        Modifier.combinedClickable(
            enabled = enabled,
            role = Role.Button,
            onLongClick = onLongClick,
            onClick = onClick,
        )
    }
    RowFrame(modifier.then(press), selected, enabled) {
        leading?.invoke()
        Column(Modifier.weight(1f)) {
            Text(title, color = color, lines = titleLines)
            detail?.let {
                Text(
                    it,
                    style = LocalType.current.label,
                    color = Palette.Muted,
                    lines = detailLines,
                )
            }
        }
        trailing()
    }
}

@Composable
private fun RowFrame(
    modifier: Modifier,
    selected: Boolean,
    enabled: Boolean,
    content: @Composable RowScope.() -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(if (selected) Palette.Selected else Color.Transparent)
            .then(modifier)
            .defaultMinSize(minHeight = Sizes.Row)
            .alpha(if (enabled) 1f else DISABLED_ALPHA)
            .padding(horizontal = Sizes.FieldPadding, vertical = Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
        content = content,
    )
}

@Composable
fun MenuRow(
    icon: Icon?,
    label: String,
    onClick: () -> Unit,
    danger: Boolean = false,
    enabled: Boolean = true,
    detail: String? = null,
    opens: Boolean = false,
) {
    val color = if (danger) Palette.Error else Palette.Text
    ListRow(
        label,
        detail = detail,
        color = color,
        enabled = enabled,
        onClick = onClick,
        leading = icon?.let {
            { Glyph(it, color = if (danger) Palette.Error else Palette.TextSecondary) }
        },
    ) {
        if (opens) {
            Glyph(Icons.ChevronRight, color = Palette.Muted)
        }
    }
}

@Composable
fun SwitchRow(
    title: String,
    on: Boolean,
    onChange: (Boolean) -> Unit,
    detail: String? = null,
    enabled: Boolean = true,
) {
    val press = Modifier.toggleable(on, enabled, Role.Switch, onValueChange = onChange)
    RowFrame(press, selected = false, enabled) {
        Column(Modifier.weight(1f)) {
            Text(title)
            detail?.let { Text(it, style = LocalType.current.label, color = Palette.Muted) }
        }
        SwitchMark(on)
    }
}

@Composable
fun RadioRow(
    title: String,
    selected: Boolean,
    onSelect: () -> Unit,
    detail: String? = null,
    enabled: Boolean = true,
    color: Color? = null,
) {
    val press = Modifier.selectable(selected, enabled, Role.RadioButton, onClick = onSelect)
    RowFrame(press, selected = false, enabled) {
        RadioMark(selected)
        color?.let {
            Box(
                Modifier
                    .size(DotSize)
                    .background(it, CircleShape),
            )
        }
        Column(Modifier.weight(1f)) {
            Text(title)
            detail?.let { Text(it, style = LocalType.current.label, color = Palette.Muted) }
        }
    }
}

@Composable
fun CheckRow(
    title: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    detail: String? = null,
    enabled: Boolean = true,
) {
    val press = Modifier.toggleable(checked, enabled, Role.Checkbox, onValueChange = onChange)
    RowFrame(press, selected = false, enabled) {
        CheckMark(checked)
        Column(Modifier.weight(1f)) {
            Text(title)
            detail?.let { Text(it, style = LocalType.current.label, color = Palette.Muted) }
        }
    }
}

@Composable
fun Choices(
    labels: List<String>,
    selected: Int,
    modifier: Modifier = Modifier,
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(Palette.Field),
    ) {
        labels.forEachIndexed { index, label ->
            Box(
                Modifier
                    .weight(1f)
                    .clip(Shapes.Small)
                    .background(if (index == selected) Palette.Selected else Color.Transparent)
                    .clickable(role = Role.Tab) { onSelect(index) }
                    .defaultMinSize(minHeight = Sizes.Row)
                    .padding(horizontal = Sizes.Gap),
                contentAlignment = Alignment.Center,
            ) {
                Line(
                    label,
                    color = if (index == selected) Palette.TextBright else Palette.TextSecondary,
                )
            }
        }
    }
}

@Composable
fun Tab(label: String, open: Boolean, onOpen: () -> Unit) {
    Box(
        Modifier
            .fillMaxHeight()
            .selectable(open, role = Role.Tab, onClick = onOpen)
            .drawBehind {
                if (open) drawRect(Palette.Accent, Offset(0f, size.height - TabLine.toPx()))
            }
            .padding(horizontal = Sizes.Gap),
        contentAlignment = Alignment.Center,
    ) {
        Line(label, color = if (open) Palette.TextBright else Palette.TextSecondary)
    }
}

@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier
            .fillMaxWidth()
            .semantics { heading() }
            .padding(
                start = Sizes.FieldPadding,
                end = Sizes.FieldPadding,
                top = Sizes.Padding,
                bottom = Sizes.Gap / 2,
            ),
        style = LocalType.current.heading,
    )
}

@Composable
fun Note(text: String, modifier: Modifier = Modifier, color: Color = Palette.Muted) {
    Text(
        text,
        modifier.padding(horizontal = Sizes.FieldPadding, vertical = Sizes.Gap / 2),
        style = LocalType.current.label,
        color = color,
    )
}

@Composable
fun Separator(modifier: Modifier = Modifier) {
    Box(
        modifier
            .fillMaxWidth()
            .height(Sizes.Line)
            .background(Palette.Line),
    )
}
