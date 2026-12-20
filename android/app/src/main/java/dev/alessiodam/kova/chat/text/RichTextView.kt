package dev.alessiodam.kova.chat.text

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import dev.alessiodam.kova.chat.DrawnPicture
import dev.alessiodam.kova.chat.Filling
import dev.alessiodam.kova.core.BlockKind
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.state.LocalEmojiImages
import dev.alessiodam.kova.state.Picture
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Text

private val QuoteBar = 2.dp
private val ListIndent = 20.dp
private val MarkerWidth = 18.dp
private val TaskPlace = Modifier.padding(top = 3.dp)
private val CellWidth = 220.dp
private val EmoticonSize = 1.5.em
private val EmoticonPixels = 32.dp
private val JumboSize = 44.sp
private val HeadingSizes = listOf(22.sp, 20.sp, 18.sp)

@Composable
fun RichTextView(
    text: PreparedText,
    revealed: Set<Int>,
    style: TextStyle = LocalType.current.body,
    modifier: Modifier = Modifier,
) {
    val base = if (text.jumbo) style.copy(fontSize = JumboSize, lineHeight = 1.15.em) else style
    Column(modifier) {
        text.parts.forEach { part ->
            when (part) {
                is TextPart.Plain -> PlainPart(part, revealed, base)
                is TextPart.Table -> TablePart(part, revealed, base)
            }
        }
    }
}

@Composable
private fun PlainPart(part: TextPart.Plain, revealed: Set<Int>, base: TextStyle) {
    val quotes = part.block.quotes.toInt()
    val step = Sizes.Gap + QuoteBar
    val place = Modifier
        .drawBehind {
            repeat(quotes) { level ->
                drawRect(
                    Palette.Dim,
                    Offset(step.toPx() * level, 0f),
                    Size(QuoteBar.toPx(), size.height),
                )
            }
        }
        .padding(start = step * quotes + ListIndent * part.block.indent.toInt())
    Box(place) {
        PartBody(part, revealed, if (quotes > 0) base.copy(color = Palette.TextSecondary) else base)
    }
}

@Composable
private fun PartBody(part: TextPart.Plain, revealed: Set<Int>, base: TextStyle) {
    when (part.block.kind) {
        BlockKind.RULE -> Box(
            Modifier
                .padding(vertical = Sizes.Gap)
                .fillMaxWidth()
                .height(Sizes.Line)
                .background(Palette.PopoverLine),
        )
        BlockKind.HEADING -> {
            val level = part.block.level.toInt().coerceAtLeast(1) - 1
            val style = base.copy(
                fontSize = HeadingSizes.getOrElse(level) { base.fontSize },
                fontWeight = FontWeight.SemiBold,
                color = Palette.TextBright,
            )
            PassageText(part.passage, revealed, style, Modifier.padding(vertical = Sizes.Gap / 2))
        }
        BlockKind.CODE -> CodeBlock(part, revealed)
        BlockKind.LIST_ITEM -> Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2)) {
            when (part.block.done) {
                null -> Text(
                    part.marker.orEmpty(),
                    Modifier.widthIn(min = MarkerWidth),
                    style = base,
                    color = Palette.TextSecondary,
                )
                true -> Glyph(Icons.CheckboxChecked, TaskPlace, MarkerWidth, label = "Done")
                false -> Glyph(Icons.Checkbox, TaskPlace, MarkerWidth, label = "Not done")
            }
            PassageText(part.passage, revealed, base)
        }
        BlockKind.SMALL -> PassageText(part.passage, revealed, LocalType.current.small)
        else -> PassageText(part.passage, revealed, base)
    }
}

@Composable
private fun TablePart(table: TextPart.Table, revealed: Set<Int>, base: TextStyle) {
    Row(
        Modifier
            .padding(vertical = Sizes.Gap / 2)
            .clip(Shapes.Small)
            .horizontalScroll(rememberScrollState()),
    ) {
        for (column in 0..<table.columns) {
            Column(
                Modifier
                    .widthIn(max = CellWidth)
                    .width(IntrinsicSize.Max),
            ) {
                table.lines.forEach { line -> Cell(line, column, revealed, base) }
            }
        }
    }
}

@Composable
private fun Cell(line: TableLine, column: Int, revealed: Set<Int>, base: TextStyle) {
    val style = if (line.header) {
        base.copy(fontWeight = FontWeight.SemiBold, color = Palette.TextBright)
    } else {
        base
    }
    Box(
        Modifier
            .fillMaxWidth()
            .background(if (line.header) Palette.Field else Palette.Surface)
            .padding(horizontal = Sizes.FieldPadding, vertical = Sizes.Gap / 2),
    ) {
        val cell = line.cells.getOrNull(column)
        if (cell == null) {
            Text("", style = style, lines = 1)
        } else {
            PassageText(cell, revealed, style, wraps = false)
        }
    }
}

@Composable
fun PassageText(
    passage: Passage,
    revealed: Set<Int>,
    style: TextStyle,
    modifier: Modifier = Modifier,
    wraps: Boolean = true,
    end: Int? = null,
    onLayout: ((TextLayoutResult) -> Unit)? = null,
) {
    val text = remember(passage, revealed, end) {
        passage.shown(revealed).let { if (end == null) it else it.subSequence(0, end) }
    }
    BasicText(
        text,
        modifier,
        style = style,
        onTextLayout = onLayout,
        softWrap = wraps,
        inlineContent = remember(passage) { emoticons(passage.emoticons) },
    )
}

private fun emoticons(media: List<MediaRef>): Map<String, InlineTextContent> =
    media.associate { emoticon ->
        val size = Placeholder(EmoticonSize, EmoticonSize, PlaceholderVerticalAlign.TextCenter)
        emoticon.key to InlineTextContent(size) { alt -> Emoticon(emoticon, alt) }
    }

@Composable
fun Emoticon(
    media: MediaRef,
    alt: String,
    modifier: Modifier = Modifier,
    size: Dp = EmoticonPixels,
) {
    val images = LocalEmojiImages.current
    val pixels = with(LocalDensity.current) { size.roundToPx() }
    val picture = images?.get(media, false, pixels)
    if (picture is Picture.Ready) {
        DrawnPicture(
            picture,
            modifier
                .fillMaxSize()
                .semantics { contentDescription = alt },
            filling = Filling.Whole,
        )
        return
    }
    LaunchedEffect(media, pixels) { images?.load(media, false, pixels) }
    Box(
        modifier
            .fillMaxSize()
            .background(Palette.Field, Shapes.Small),
    )
}
