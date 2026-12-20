package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.text.plainText
import dev.alessiodam.kova.compose.CompletionList
import dev.alessiodam.kova.compose.Room
import dev.alessiodam.kova.core.Image
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.NamePair
import dev.alessiodam.kova.core.RichText
import dev.alessiodam.kova.core.excludedSentence
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.ChatModel
import dev.alessiodam.kova.state.Conversation
import dev.alessiodam.kova.state.shownName
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.transfers.Spot
import dev.alessiodam.kova.transfers.TransferRow
import dev.alessiodam.kova.transfers.placeTransfers
import dev.alessiodam.kova.transfers.turn
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.MessageSkeleton
import dev.alessiodam.kova.ui.Text
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first

private val FadeHeight = 20.dp
private const val DRAFT_DELAY_MS = 1_000L
private const val FIRST_TRANSFERS = 3

@Composable
fun ConversationView(
    state: AppState,
    chat: ChatModel,
    conversation: Conversation,
    placeholder: String,
    modifier: Modifier = Modifier,
) {
    val actions = remember(conversation) { ModelActions(state, chat, conversation) }
    val composer = conversation.composer
    LaunchedEffect(composer) {
        snapshotFlow { composer.text.text }.collectLatest {
            composer.textChanged()
            delay(DRAFT_DELAY_MS)
            composer.storeDraft()
        }
    }
    LaunchedEffect(composer) {
        snapshotFlow {
            Triple(composer.text.text, composer.text.selection, chat.members.suggestions)
        }.collectLatest { composer.complete() }
    }
    val person = chat.room.directUser.takeIf { conversation.rootId == null }
    val own = state.people.userId
    val spots by remember(state.transfers, person, own) {
        derivedStateOf {
            state.transfers.entries.filter { it.transfer.userId == person }
                .map { Spot(it.id, it.turn(own)) }
        }
    }
    val atEnd = conversation.focus == null || conversation.reachedEnd
    val placed = remember(conversation.rows, spots, conversation.reachedStart, atEnd) {
        placeTransfers(conversation.rows, spots, conversation.reachedStart, atEnd)
    }
    val list = rememberSaveable(conversation, conversation.loaded, saver = LazyListState.Saver) {
        LazyListState()
    }
    val scope = rememberCoroutineScope()
    val glide = remember(list) { Glide(list, scope) }
    val room = remember(conversation, glide) {
        Room({ conversation.focus == null && glide.atNewest }) {
            snapshotFlow { glide.runs }.first { it }
        }
    }
    val writable = canWrite(chat.room, conversation)
    Column(modifier) {
        Box(Modifier.weight(1f)) {
            val empty = conversation.rootId == null && conversation.reachedStart &&
                conversation.rows.none { it is ChatRow.Text }
            if (empty) {
                Column {
                    RoomStart(state, chat.room, Modifier.weight(1f))
                    placed.above.asReversed().take(FIRST_TRANSFERS).asReversed().forEach { spot ->
                        key(spot.id) { TransferRow(state, spot, null) }
                    }
                    if (placed.above.isNotEmpty()) {
                        Spacer(Modifier.height(Sizes.Gap))
                    }
                }
            } else if (conversation.loaded) {
                CompositionLocalProvider(LocalChatActions provides actions) {
                    key(glide) {
                        TimelineView(
                            glide,
                            placed,
                            conversation.revealed,
                            conversation.expandedRuns,
                            conversation.target,
                            conversation.focus != null,
                            conversation.reachedStart,
                            state.clock,
                            pagesLoaded = conversation.pagesLoaded,
                            sent = composer.sent,
                            inThread = conversation.rootId != null,
                            leftAt = conversation.leftAt,
                            canReply = writable,
                        ) { spot, after -> TransferRow(state, spot, after) }
                    }
                }
            } else {
                MessageSkeleton()
            }
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(FadeHeight)
                    .background(Brush.verticalGradient(listOf(Palette.Background, Color.Transparent))),
            )
        }
        if (conversation.rootId == null) {
            if (chat.typing.isEmpty()) ExcludedLine(chat.excluded) else TypingLine(chat.typing)
        }
        composer.completion?.takeIf { writable }?.let { CompletionList(it, composer::accept) }
        composer.error?.let {
            Text(
                it,
                Modifier.padding(horizontal = Sizes.Padding, vertical = Sizes.Gap / 2),
                style = LocalType.current.label,
                color = Palette.Error,
            )
        }
        Writing(state, chat, conversation, placeholder, room)
    }
}

@Composable
private fun TypingLine(people: List<NamePair>) {
    typingText(people.map { shownName(it.id, it.name) })?.let {
        Line(
            it,
            Modifier.padding(horizontal = Sizes.Padding, vertical = Sizes.Gap / 2),
            style = LocalType.current.small,
        )
    }
}

@Composable
private fun ExcludedLine(people: List<NamePair>) {
    excludedSentence(people.map { shownName(it.id, it.name) })?.let {
        Text(
            it,
            Modifier.padding(horizontal = Sizes.Padding, vertical = Sizes.Gap / 2),
            style = LocalType.current.small,
        )
    }
}

fun typingText(names: List<String>): String? = when (names.size) {
    0 -> null
    1 -> "${names[0]} is typing"
    2 -> "${names[0]} and ${names[1]} are typing"
    else -> "Several people are typing"
}

fun plainOf(message: Message): String = when (val body = message.body) {
    is MessageBody.Text -> body.plain
    is MessageBody.Image -> captionText(body.value.caption)
    is MessageBody.Video -> captionText(body.value.caption)
    is MessageBody.Audio -> captionText(body.value.caption)
    is MessageBody.File -> captionText(body.value.caption)
    is MessageBody.Gallery -> captionText(body.value.caption)
    else -> ""
}

private fun captionText(caption: RichText?) = caption?.let(::plainText).orEmpty()
