package dev.alessiodam.kova.state

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.ChatRow
import dev.alessiodam.kova.chat.RowBuilder
import dev.alessiodam.kova.compose.ComposerModel
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Event
import dev.alessiodam.kova.core.ListKind
import dev.alessiodam.kova.core.MessageId
import dev.alessiodam.kova.core.NamePair
import dev.alessiodam.kova.core.Reading
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.core.ThreadCommand
import dev.alessiodam.kova.core.ThreadEntry
import dev.alessiodam.kova.core.ThreadEvent
import dev.alessiodam.kova.members.MembersModel
import dev.alessiodam.kova.search.SearchModel

sealed interface Side {
    data object Members : Side
    data object Threads : Side
    data object Pins : Side
    data class Search(val model: SearchModel) : Side
    data class Thread(val conversation: Conversation, val fromList: Boolean) : Side
}

@Stable
class ChatModel(
    private val client: ClientInterface,
    opened: RoomSummary,
    private val composer: (roomId: String, rootId: String?) -> ComposerModel,
    builder: (reveal: (String, Int) -> Unit) -> RowBuilder,
) {
    private val builder = builder
    var room by mutableStateOf(opened)
    val main = conversation(null)
    val members = MembersModel(client, room.id)
    var pins by mutableStateOf(emptySet<String>())
        private set
    var typing by mutableStateOf(emptyList<NamePair>())
        private set
    var excluded by mutableStateOf(emptyList<NamePair>())
        private set
    var side by mutableStateOf<Side?>(null)
        private set
    var pinned by mutableStateOf(emptyList<ChatRow.Text>())
        private set
    private val pinnedItems = FollowedList<ChatRow?> { client.listBroken(ListKind.PINS) }
    private val pinBuilder = builder { _, _ -> }
    var threads by mutableStateOf<List<ThreadEntry>?>(null)
        private set
    var moreThreads by mutableStateOf(false)
        private set
    private var reading: Reading = Reading.Newest
    private var active = true
    private var until: MessageId? = null
    val conversations get() = listOfNotNull(main, thread)
    private val thread get() = (side as? Side.Thread)?.conversation

    fun handle(event: Event) {
        when (event) {
            is Event.HistoryLoaded -> main.historyLoaded(event.reachedStart)
            is Event.Draft -> when (event.threadId) {
                null -> main
                thread?.rootId -> thread
                else -> null
            }?.composer?.draftLoaded(event.draft)
            is Event.Members -> members.loaded(event.listing)
            is Event.Server -> members.handle(event.value)
            is Event.Typing -> typing = event.users
            is Event.Excluded -> excluded = event.users
            is Event.NewerLoaded -> main.newerLoaded(event.reachedEnd)
            is Event.PinnedTimeline -> {
                if (pinnedItems.apply(event.changes.map { it.step(pinBuilder::build) })) {
                    pinned = pinnedItems.items.filterIsInstance<ChatRow.Text>().asReversed()
                }
            }
            is Event.Pins -> pins = event.eventIds.toSet()
            else -> Unit
        }
    }

    fun threadEvent(event: ThreadEvent) {
        when (event) {
            is ThreadEvent.Timeline ->
                thread?.takeIf { it.rootId == event.rootId }?.timelineChanged(event.changes)
            is ThreadEvent.HistoryLoaded ->
                thread?.takeIf { it.rootId == event.rootId }?.historyLoaded(event.reachedStart)
            is ThreadEvent.Listed -> if (event.roomId == room.id) {
                threads = event.threads
                moreThreads = event.more
            }
        }
    }

    fun show(next: Side?) {
        if (next == side) {
            return
        }
        leave(side)
        side = next
        when (next) {
            Side.Threads -> client.thread(ThreadCommand.ShowList(true))
            Side.Pins -> client.showPins(true)
            else -> Unit
        }
    }

    fun openThread(rootId: String) {
        val fromList = side == Side.Threads
        leave(side)
        side = Side.Thread(conversation(rootId), fromList)
        client.thread(ThreadCommand.Open(rootId))
    }

    fun closeSide() = show(if ((side as? Side.Thread)?.fromList == true) Side.Threads else null)

    fun setActive(shown: Boolean) {
        active = shown
        sendReading()
    }

    fun scrolledTo(message: MessageId?) {
        until = message
        sendReading()
    }

    private fun sendReading() {
        val last = until
        val next = when {
            !active -> Reading.Paused
            last == null -> Reading.Newest
            else -> Reading.Until(last)
        }
        if (next != reading) {
            reading = next
            client.setReading(next)
        }
    }

    fun storeDrafts() {
        main.composer.storeDraft()
        thread?.composer?.storeDraft()
    }

    fun discardVoice() {
        main.composer.discardVoice()
        thread?.composer?.discardVoice()
    }

    private fun conversation(rootId: String?) =
        Conversation(client, room.id, rootId, composer(room.id, rootId), builder)

    private fun leave(left: Side?) {
        when (left) {
            is Side.Thread -> {
                left.conversation.composer.storeDraft()
                left.conversation.composer.discardVoice()
                client.thread(ThreadCommand.Close)
            }
            Side.Threads -> client.thread(ThreadCommand.ShowList(false))
            Side.Pins -> {
                client.showPins(false)
                pinnedItems.restart()
                pinned = emptyList()
            }
            else -> Unit
        }
    }
}
