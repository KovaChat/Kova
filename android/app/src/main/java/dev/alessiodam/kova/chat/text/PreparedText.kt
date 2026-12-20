package dev.alessiodam.kova.chat.text

import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle as TextSpan
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.BaselineShift
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import dev.alessiodam.kova.core.Block
import dev.alessiodam.kova.core.BlockKind
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.RichText
import dev.alessiodam.kova.core.Span
import dev.alessiodam.kova.core.SpanStyle
import dev.alessiodam.kova.core.Token
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.ui.withColorCross

private const val MENTION_PREFIX = "https://matrix.to/#/@"
private const val USER_PREFIX = "https://matrix.to/#/"
private const val CELL_BREAK = '\t'
private const val READABLE_CHANNEL = 96u
private const val OPAQUE = 0xff000000u
private val ScriptSize = 0.75.em

@Immutable
class Passage(
    private val spans: List<Span>,
    private val code: List<Token>?,
    private val firstSecret: Int,
    private val mono: FontFamily,
    private val nicknames: Map<String, String>,
    private val onReveal: (Int) -> Unit,
) {
    val emoticons: List<MediaRef> = spans.mapNotNull { it.emoticon }.distinct()
    private val hidden = build(emptySet())

    fun shown(revealed: Set<Int>) = if (revealed.isEmpty()) hidden else build(revealed)

    private fun build(revealed: Set<Int>): AnnotatedString = buildAnnotatedString {
        var secret = firstSecret - 1
        var open = false
        spans.forEach { span ->
            if (span.style.spoiler && !open) {
                secret += 1
            }
            open = span.style.spoiler
            if (open && secret !in revealed) {
                addSecret(span, secret)
            } else {
                addSpan(span)
            }
        }
        code?.forEach { token ->
            val style = TextSpan(Palette.code(token.kind))
            addStyle(style, token.start.toInt(), token.end.toInt())
        }
    }

    private fun AnnotatedString.Builder.addSecret(span: Span, secret: Int) {
        val hidden = TextSpan(color = Palette.Selected, background = Palette.Selected)
        val link = LinkAnnotation.Clickable("spoiler", TextLinkStyles(hidden)) { onReveal(secret) }
        withLink(link) { append(span.text) }
    }

    private fun AnnotatedString.Builder.addSpan(span: Span) {
        val emoticon = span.emoticon
        val user = mentionedUser(span)
        val link = span.link
        val style = textSpan(span.style, link != null, user != null)
        val text = when {
            code != null -> span.text
            user == null -> span.text.withColorCross()
            else -> "@${nicknames[user] ?: span.text.removePrefix("@")}"
        }
        when {
            emoticon != null -> appendInlineContent(emoticon.key, span.text.ifEmpty { "emoji" })
            link != null -> withLink(LinkAnnotation.Url(link, TextLinkStyles(style))) { append(text) }
            else -> withStyle(style) { append(text) }
        }
    }

    private fun textSpan(style: SpanStyle, link: Boolean, mention: Boolean): TextSpan {
        val code = (style.code || style.math) && this.code == null
        val given = style.color?.takeIf { style.background != null || readable(it) }
        val background = style.background?.let { Color((it or OPAQUE).toInt()) }
        val lines = buildList {
            if (style.strike) add(TextDecoration.LineThrough)
            if (style.underline || link && !mention) add(TextDecoration.Underline)
        }
        return TextSpan(
            color = when {
                mention -> Palette.TextBright
                given != null -> Color((given or OPAQUE).toInt())
                else -> Color.Unspecified
            },
            fontWeight = if (style.bold || mention) FontWeight.SemiBold else null,
            fontStyle = if (style.italic) FontStyle.Italic else null,
            fontFamily = if (code) mono else null,
            fontSize = if (style.superscript || style.subscript) ScriptSize else TextUnit.Unspecified,
            baselineShift = when {
                style.superscript -> BaselineShift.Superscript
                style.subscript -> BaselineShift.Subscript
                else -> null
            },
            background = background ?: if (code || mention) Palette.Selected else Color.Unspecified,
            textDecoration = if (lines.isEmpty()) null else TextDecoration.combine(lines),
        )
    }
}

@Immutable
class TableLine(val header: Boolean, val cells: List<Passage>)

@Immutable
sealed interface TextPart {
    class Plain(val block: Block, val passage: Passage) : TextPart {
        val marker = if (block.kind == BlockKind.LIST_ITEM) {
            block.number?.let { "$it." } ?: "•"
        } else {
            null
        }
    }

    class Table(val lines: List<TableLine>) : TextPart {
        val columns = lines.maxOf { it.cells.size }
    }
}

@Immutable
class PreparedText(val parts: List<TextPart>, val jumbo: Boolean)

class TextPreparer(
    private val mono: FontFamily,
    private val nicknames: Map<String, String> = emptyMap(),
) {
    fun prepare(rich: RichText, onReveal: (Int) -> Unit): PreparedText {
        val parts = mutableListOf<TextPart>()
        val table = mutableListOf<TableLine>()
        var secrets = 0
        fun passage(spans: List<Span>, code: List<Token>?) =
            Passage(spans, code, secrets, mono, nicknames, onReveal).also {
                secrets += spoilers(spans)
            }
        fun endTable() {
            if (table.isNotEmpty()) {
                parts.add(TextPart.Table(table.toList()))
                table.clear()
            }
        }
        rich.blocks.forEach { block ->
            when (block.kind) {
                BlockKind.TABLE_HEADER, BlockKind.TABLE_ROW -> table.add(
                    TableLine(
                        block.kind == BlockKind.TABLE_HEADER,
                        cells(block.spans).map { passage(it, null) },
                    ),
                )
                else -> {
                    endTable()
                    val text = passage(block.spans, block.tokens.takeIf { block.kind == BlockKind.CODE })
                    parts.add(TextPart.Plain(block, text))
                }
            }
        }
        endTable()
        return PreparedText(parts, rich.jumbo)
    }
}

fun plainText(rich: RichText): String =
    rich.blocks.joinToString("\n", transform = ::plainText)

fun plainText(block: Block): String = block.spans.joinToString("") { it.text }

private fun spoilers(spans: List<Span>): Int = spans.indices.count { index ->
    spans[index].style.spoiler && (index == 0 || !spans[index - 1].style.spoiler)
}

private fun cells(spans: List<Span>): List<List<Span>> {
    val cells = mutableListOf(mutableListOf<Span>())
    spans.forEach { span ->
        span.text.split(CELL_BREAK).forEachIndexed { index, text ->
            if (index > 0) {
                cells.add(mutableListOf())
            }
            if (text.isNotEmpty()) {
                cells.last().add(span.copy(text = text.replace('\n', ' ')))
            }
        }
    }
    return cells
}

fun mentionedUser(span: Span): String? = span.link
    ?.takeIf { it.startsWith(MENTION_PREFIX) }
    ?.removePrefix(USER_PREFIX)
    ?.substringBefore('?')

private fun readable(color: UInt) =
    listOf(color shr 16, color shr 8, color).any { (it and 0xffu) >= READABLE_CHANNEL }
