package dev.alessiodam.kova.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes

private const val CROSS = "\u274c"
private const val COLOR_CROSS = "\u274c\ufe0f"

fun String.withColorCross(): String =
    if (CROSS in this) replace(COLOR_CROSS, CROSS).replace(CROSS, COLOR_CROSS) else this

@Composable
fun Text(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalType.current.body,
    color: Color = style.color,
    align: TextAlign = TextAlign.Start,
    lines: Int = Int.MAX_VALUE,
) {
    BasicText(
        text = text.withColorCross(),
        modifier = modifier,
        style = style.copy(color = color, textAlign = align),
        maxLines = lines,
        overflow = TextOverflow.Ellipsis,
    )
}

@Composable
fun Text(
    text: AnnotatedString,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalType.current.body,
    lines: Int = Int.MAX_VALUE,
) {
    BasicText(
        text = text,
        modifier = modifier,
        style = style,
        maxLines = lines,
        overflow = TextOverflow.Ellipsis,
    )
}

@Composable
fun Line(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalType.current.body,
    color: Color = style.color,
) = Text(text, modifier, style, color, lines = 1)

@Composable
fun Glyph(
    icon: Icon,
    modifier: Modifier = Modifier,
    size: Dp = Sizes.Icon,
    color: Color = Palette.TextSecondary,
    label: String? = null,
) {
    val fontSize = with(LocalDensity.current) { size.toSp() }
    val style = LocalType.current.body.copy(
        fontFamily = LocalType.current.icons,
        fontSize = fontSize,
        lineHeight = TextUnit.Unspecified,
        color = color,
    )
    Box(
        modifier
            .size(size)
            .clearAndSetSemantics { label?.let { contentDescription = it } },
        contentAlignment = Alignment.Center,
    ) {
        BasicText(
            icon.glyph,
            Modifier.wrapContentSize(unbounded = true),
            style = style,
            softWrap = false,
        )
    }
}
