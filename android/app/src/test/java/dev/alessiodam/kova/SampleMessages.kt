package dev.alessiodam.kova

import dev.alessiodam.kova.core.Block
import dev.alessiodam.kova.core.BlockKind
import dev.alessiodam.kova.core.Fold
import dev.alessiodam.kova.core.MediaVisibility
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.MessageId
import dev.alessiodam.kova.core.RichText
import dev.alessiodam.kova.core.SendState
import dev.alessiodam.kova.core.Span
import dev.alessiodam.kova.core.SpanStyle
import dev.alessiodam.kova.core.Token

fun styleOf(
    spoiler: Boolean = false,
) = SpanStyle(
    bold = false,
    italic = false,
    code = false,
    strike = false,
    underline = false,
    spoiler = spoiler,
    superscript = false,
    subscript = false,
    math = false,
    color = null,
    background = null,
)

fun spanOf(text: String, style: SpanStyle = styleOf(), link: String? = null) =
    Span(text, style, link, null)

fun richOf(vararg spans: Span) = RichText(listOf(blockOf(BlockKind.PARAGRAPH, *spans)), false)

fun blockOf(
    kind: BlockKind,
    vararg spans: Span,
    tokens: List<Token> = emptyList(),
    fold: Fold? = null,
) = Block(
    kind = kind,
    spans = spans.toList(),
    indent = 0u,
    number = null,
    done = null,
    level = 0u,
    language = null,
    tokens = tokens,
    fold = fold,
    quotes = 0u,
)

fun textBody(text: String) = MessageBody.Text(text, richOf(spanOf(text)))

fun sampleMessage(
    id: String,
    sender: String,
    minutes: Int,
    body: MessageBody = textBody("message $id"),
) = Message(
    id = MessageId(id, true),
    senderId = "@${sender.lowercase()}:localhost",
    senderName = sender,
    senderAvatar = null,
    timestampMs = 1_797_000_000_000uL + minutes.toULong() * 60_000uL,
    body = body,
    edited = false,
    own = sender == "Alice",
    mentionsMe = false,
    state = SendState.SENT,
    failure = null,
    uploadPercent = null,
    warning = null,
    editable = sender == "Alice",
    notice = false,
    forwarded = null,
    reply = null,
    reactions = emptyList(),
    thread = null,
    readBy = emptyList(),
    links = emptyList(),
    media = MediaVisibility.NONE,
    album = null,
)
