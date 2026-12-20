package dev.alessiodam.kova.chat

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onPlaced
import dev.alessiodam.kova.chat.text.LocalGrowDown
import dev.alessiodam.kova.core.MessageId
import dev.alessiodam.kova.state.LocalBlocks
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.transfers.Placed
import dev.alessiodam.kova.transfers.Spot
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.Text
import kotlinx.coroutines.launch

private const val LOAD_AHEAD = 15
private const val NEAR_END = 3

@Composable
fun TimelineView(
    glide: Glide,
    placed: Placed,
    revealed: Map<String, Set<Int>>,
    expandedRuns: Set<String>,
    target: String?,
    focused: Boolean,
    reachedStart: Boolean,
    clock: Clock,
    modifier: Modifier = Modifier,
    pagesLoaded: Int = 0,
    sent: Int = 0,
    inThread: Boolean = false,
    leftAt: ULong? = null,
    canReply: Boolean = true,
    transfer: @Composable (spot: Spot, after: ULong?) -> Unit,
) {
    val list = glide.list
    val actions = LocalChatActions.current
    val blocks = LocalBlocks.current
    val rows = placed.rows
    val newestFirst = remember(rows) { rows.asReversed() }
    if (!focused) {
        StickToEnd(glide, newestFirst.firstOrNull())
    }
    val mark = jumpTarget(glide, newestFirst, target, leftAt, actions)
    val swipe = rememberSwipeArea { list.isScrollInProgress }
    val nearEnd by remember { derivedStateOf { list.firstVisibleItemIndex < NEAR_END } }
    LaunchedEffect(nearEnd, focused, pagesLoaded, rows.size) {
        if (nearEnd && focused) {
            actions.loadNewer()
        }
    }
    LaunchedEffect(sent) {
        if (sent > 0 && !glide.follows) {
            list.scrollToItem(0)
        }
    }
    val nearStart by remember {
        derivedStateOf {
            val last = list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
            last >= list.layoutInfo.totalItemsCount - LOAD_AHEAD
        }
    }
    LaunchedEffect(nearStart, pagesLoaded, rows.size, reachedStart) {
        if (nearStart && !reachedStart && rows.isNotEmpty()) {
            actions.loadOlder()
        }
    }
    val newest by rememberUpdatedState(newestFirst)
    LaunchedEffect(list) {
        snapshotFlow { if (list.isScrollInProgress) -1 else list.firstVisibleItemIndex }
            .collect { first ->
                if (first >= 0) {
                    actions.reading(if (first <= NEAR_END) null else lastSent(newest, first))
                }
            }
    }
    Box(
        modifier
            .fillMaxSize()
            .clipToBounds()
            .onPlaced { swipe.place = it },
    ) {
        LazyColumn(
            Modifier
                .fillMaxSize()
                .graphicsLayer { translationY = glide.shift },
            list,
            reverseLayout = true,
            contentPadding = PaddingValues(vertical = Sizes.Gap),
        ) {
            itemsIndexed(
                newestFirst,
                key = { _, row -> row.key },
                contentType = { _, row -> row::class },
            ) { index, row ->
                val hidden = hiddenReason(row, blocks)
                Column {
                    if (hidden != null) {
                        val older = newestFirst.getOrNull(index + 1)
                        if (older == null || hiddenReason(older, blocks) == null) {
                            HiddenLine(hidden) { blocks?.show(hiddenRun(newestFirst, index, blocks)) }
                        }
                    } else {
                        if (row is ChatRow.Text && row.opensUnread) {
                            NewLine()
                        }
                        when (row) {
                            is ChatRow.Day -> DayLine(row.label)
                            is ChatRow.Change -> ChangeLine(row, row.run?.head in expandedRuns)
                            is ChatRow.Text -> if (row.album != Album.Part) CompositionLocalProvider(
                                LocalGrowDown provides remember(list, row.key) {
                                    { growth -> list.growDown(row.key, growth) }
                                },
                            ) {
                                MessageItem(
                                    row,
                                    revealed,
                                    mark.takeIf { row.holds(it.key) },
                                    clock,
                                    !inThread,
                                    swipe.takeIf { canReply && row.message.replyable },
                                )
                            }
                        }
                    }
                    placed.below[row.key]?.forEachIndexed { number, spot ->
                        val joined = spot.joined && (hidden == null || number > 0)
                        key(spot.id) { transfer(spot.copy(joined = joined), (row as? ChatRow.Text)?.message?.timestampMs) }
                    }
                }
            }
            items(placed.above.asReversed(), { it.id }) { transfer(it, null) }
            if (!reachedStart) {
                item("older") {
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .height(Sizes.Row),
                        contentAlignment = Alignment.Center,
                    ) { Spinner() }
                }
            }
        }
        UnreadBar(list, newestFirst, onJump = actions::jumpToUnread)
        ToEnd(glide, focused, actions::toNewest, Modifier.align(Alignment.BottomEnd))
    }
}

private fun LazyListState.growDown(key: String, growth: Int) {
    layoutInfo.visibleItemsInfo.find { it.key == key }?.let { item ->
        requestScrollToItem(item.index, growth - item.offset)
    }
}

private fun lastSent(newestFirst: List<ChatRow>, from: Int): MessageId? =
    newestFirst.asSequence().drop(from)
        .firstNotNullOfOrNull { row -> (row as? ChatRow.Text)?.message?.id?.takeIf { it.sent } }

@Composable
private fun StickToEnd(glide: Glide, newest: ChatRow?) {
    val atEnd by remember { derivedStateOf { glide.follows } }
    val follows by rememberUpdatedState(atEnd)
    val rowsBefore = remember(newest?.key) {
        Snapshot.withoutReadObservation { glide.list.layoutInfo.totalItemsCount }
    }
    var opened by remember { mutableStateOf(false) }
    LaunchedEffect(newest?.key) {
        if (follows) {
            glide.toNewest(rowsBefore, opened && (newest as? ChatRow.Text)?.sending == true)
        }
        opened = true
    }
}

@Composable
private fun ToEnd(
    glide: Glide,
    focused: Boolean,
    onNewest: () -> Unit,
    modifier: Modifier,
) {
    val list = glide.list
    val arrive = glide.arrival()
    val away by remember { derivedStateOf { list.firstVisibleItemIndex > NEAR_END } }
    val scope = rememberCoroutineScope()
    if (away || focused) {
        IconButton(
            Icons.ArrowDown,
            "Jump to present",
            {
                if (focused) {
                    onNewest()
                } else {
                    scope.launch {
                        list.scrollToItem(0)
                        arrive(false)
                    }
                }
            },
            modifier.padding(Sizes.Padding),
            selected = true,
        )
    }
}
