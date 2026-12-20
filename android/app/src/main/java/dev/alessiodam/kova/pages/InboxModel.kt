package dev.alessiodam.kova.pages

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.InboxAnswer
import dev.alessiodam.kova.core.InboxChange
import dev.alessiodam.kova.core.InboxEntry
import dev.alessiodam.kova.core.InboxPage
import dev.alessiodam.kova.core.InboxReason
import dev.alessiodam.kova.core.InboxRequest
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.members.nextRequestId

private const val ROOM_WORD = "@room"
private val Wildcards = charArrayOf('*', '?')

class InboxModel(private val client: ClientInterface) {
    var mentionsOnly by mutableStateOf(true)
        private set
    var entries by mutableStateOf(emptyList<InboxEntry>())
        private set
    var loading by mutableStateOf(true)
        private set
    var problem by mutableStateOf<String?>(null)
        private set
    var next by mutableStateOf<String?>(null)
        private set
    private var id = 0uL

    fun open(mentions: Boolean = mentionsOnly) {
        mentionsOnly = mentions
        entries = emptyList()
        next = null
        id = nextRequestId()
        load()
    }

    fun close() {
        id = 0uL
        entries = emptyList()
        loading = true
        client.closeInbox()
    }

    fun loadMore() {
        if (next != null && !loading && problem == null) {
            load()
        }
    }

    fun load() {
        loading = true
        problem = null
        client.loadInbox(InboxRequest(id, mentionsOnly, next))
    }

    fun loaded(id: ULong, page: InboxAnswer) {
        if (id != this.id) {
            return
        }
        when (page) {
            is InboxAnswer.Loaded -> show(entries, page.value)
            is InboxAnswer.Failed -> {
                loading = false
                problem = page.problem.message
            }
        }
    }

    fun changed(id: ULong, changes: List<InboxChange>) {
        if (id != this.id) {
            return
        }
        changes.forEach { change ->
            if (change is InboxChange.Reset) {
                show(emptyList(), change.value)
            } else {
                entries = entries.with(change)
            }
        }
    }

    fun markRead(roomIds: Set<String>) {
        entries = entries.map { if (it.roomId in roomIds) it.copy(read = true) else it }
        client.changeMembership(MembershipChange.MarkRead(roomIds.toList()))
    }

    private fun show(before: List<InboxEntry>, page: InboxPage) {
        entries = (before + page.entries).distinctBy { it.eventId }
        next = page.next
        loading = false
        problem = null
    }
}

fun List<InboxEntry>.with(change: InboxChange): List<InboxEntry> = when (change) {
    is InboxChange.Added -> {
        val others = filter { it.eventId != change.value.eventId }
        val place = others.indexOfFirst { it.timestampMs <= change.value.timestampMs }
        val index = if (place < 0) others.size else place
        others.subList(0, index) + change.value + others.subList(index, others.size)
    }
    is InboxChange.Updated -> map { if (it.eventId == change.value.eventId) change.value else it }
    is InboxChange.Removed -> filter { it.eventId != change.value }
    is InboxChange.Reset -> change.value.entries
}

sealed interface InboxRow {
    val key: String

    data class Day(override val key: String, val label: String) : InboxRow

    data class Room(
        override val key: String,
        val id: String,
        val name: String,
        val unread: Boolean,
    ) : InboxRow

    data class Entry(val entry: InboxEntry) : InboxRow {
        override val key get() = entry.eventId
    }
}

// The oldest entry names a heading, so new entries above it don't move the list.
fun inboxRows(entries: List<InboxEntry>, day: (ULong) -> String): List<InboxRow> =
    entries.runsBy { day(it.timestampMs) }.flatMap { (label, ofDay) ->
        val heading = InboxRow.Day("day ${ofDay.last().eventId}", label)
        listOf(heading) + ofDay.runsBy { it.roomId }.flatMap { (roomId, block) ->
            val oldest = block.last()
            val unread = block.any { !it.read }
            listOf(InboxRow.Room("room ${oldest.eventId}", roomId, oldest.roomName, unread)) +
                block.map(InboxRow::Entry)
        }
    }

private fun <K> List<InboxEntry>.runsBy(key: (InboxEntry) -> K): List<Pair<K, List<InboxEntry>>> {
    val runs = ArrayList<Pair<K, MutableList<InboxEntry>>>()
    forEach { entry ->
        val next = key(entry)
        val last = runs.lastOrNull()
        if (last != null && last.first == next) {
            last.second += entry
        } else {
            runs += next to mutableListOf(entry)
        }
    }
    return runs
}

fun markedWords(reason: InboxReason, ownNames: List<String>): List<String> = when (reason) {
    InboxReason.Mention, InboxReason.Reply -> ownNames
    InboxReason.RoomMention -> listOf(ROOM_WORD)
    is InboxReason.Keyword -> listOf(reason.value.split(*Wildcards).maxBy { it.length })
    InboxReason.Direct, InboxReason.Message -> emptyList()
}

fun reasonText(reason: InboxReason, nameShown: Boolean): String? = when (reason) {
    InboxReason.Mention -> "Mentions you".takeIf { !nameShown }
    InboxReason.RoomMention -> "Mentions everyone"
    is InboxReason.Keyword -> "Keyword: ${reason.value}"
    InboxReason.Reply -> "Reply to you"
    InboxReason.Direct, InboxReason.Message -> null
}
