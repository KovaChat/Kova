package dev.alessiodam.kith.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import dev.alessiodam.kith.core.InboxEntry
import dev.alessiodam.kith.state.AppState
import dev.alessiodam.kith.state.jumpTo
import dev.alessiodam.kith.state.openWhenJoined
import dev.alessiodam.kith.theme.Icons
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Sizes
import dev.alessiodam.kith.ui.IconButton
import dev.alessiodam.kith.ui.ListPane
import dev.alessiodam.kith.ui.MessageSkeleton
import dev.alessiodam.kith.ui.Note
import dev.alessiodam.kith.ui.SectionLabel
import dev.alessiodam.kith.ui.Tab
import dev.alessiodam.kith.ui.Text

private const val LOAD_AHEAD = 6
private const val NO_MENTIONS =
    "Nobody needs you right now. Mentions, replies to you and your keywords from all rooms show up here."
private const val NO_MESSAGES = "Nothing new yet. Messages that notify you show up here."

@Composable
fun InboxPage(state: AppState, onBack: () -> Unit) {
    val inbox = state.inbox
    DisposableEffect(inbox) {
        inbox.open()
        onDispose(inbox::close)
    }
    key(inbox.mentionsOnly) {
        val list = rememberLazyListState()
        val clock = state.clock
        val entries = inbox.entries.filter { state.blocks.person(it.senderId) == null }
        val rows = remember(entries, clock) { inboxRows(entries) { clock.day(it) } }
        SideEffect { if (!list.canScrollBackward) list.requestScrollToItem(0) }
        LoadAhead(inbox, list)
        ListPane(
            "Inbox",
            onBack,
            actions = {
                Tab("Mentions", inbox.mentionsOnly) { inbox.open(mentions = true) }
                Tab("All", !inbox.mentionsOnly) { inbox.open(mentions = false) }
                Spacer(Modifier.weight(1f))
                val unread = state.unreadRooms()
                if (unread.isNotEmpty()) {
                    IconButton(Icons.CheckAll, "Mark all as read", { inbox.markRead(unread) })
                }
            },
            titleFills = false,
            list = list,
        ) {
            items(rows, InboxRow::key, { it::class }) { row ->
                when (row) {
                    is InboxRow.Day -> SectionLabel(row.label)
                    is InboxRow.Room -> RoomHeading(state, row) { inbox.markRead(setOf(row.id)) }
                    is InboxRow.Entry -> InboxEntryRow(state, row.entry) {
                        onBack()
                        state.openEntry(row.entry)
                    }
                }
            }
            when {
                inbox.problem != null -> item("end") { Failure(inbox) }
                inbox.loading && rows.isEmpty() -> item("end") { MessageSkeleton() }
                inbox.loading -> item("end") { Note("Loading more") }
                rows.isEmpty() && inbox.next == null -> item("end") {
                    Box(Modifier.fillParentMaxSize(), contentAlignment = Alignment.Center) {
                        Text(
                            if (inbox.mentionsOnly) NO_MENTIONS else NO_MESSAGES,
                            Modifier.padding(Sizes.Padding),
                            color = Palette.Muted,
                            align = TextAlign.Center,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun LoadAhead(inbox: InboxModel, list: LazyListState) {
    val nearEnd by remember(list) {
        derivedStateOf {
            val last = list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
            last + LOAD_AHEAD >= list.layoutInfo.totalItemsCount
        }
    }
    LaunchedEffect(nearEnd, inbox.next, inbox.loading) { if (nearEnd) inbox.loadMore() }
}

@Composable
private fun Failure(inbox: InboxModel) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Note(inbox.problem.orEmpty(), Modifier.weight(1f), color = Palette.Error)
        SmallAction("Try again", inbox::load)
    }
}

private fun AppState.unreadRooms(): Set<String> {
    val listed = inbox.entries.filter { !it.read }.map { it.roomId }
    val unread = rooms.all.filter {
        it.unreadMessages > 0u || it.unreadMentions > 0u || it.markedUnread
    }
    return (listed + unread.map { it.id }).toSet()
}

private fun AppState.openEntry(entry: InboxEntry) {
    val thread = entry.threadId
    if (thread == null) {
        jumpTo(entry.roomId, entry.eventId)
    } else {
        openWhenJoined(entry.roomId)
        chatOf(entry.roomId)?.openThread(thread)
    }
}
