package dev.alessiodam.kova.state

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.ChatRow
import dev.alessiodam.kova.chat.RowBuilder
import dev.alessiodam.kova.chat.arrange
import dev.alessiodam.kova.compose.ComposerModel
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.ListKind
import dev.alessiodam.kova.core.ThreadCommand
import dev.alessiodam.kova.core.TimelineChange

@Stable
class Conversation(
    private val client: ClientInterface,
    private val roomId: String,
    val rootId: String?,
    val composer: ComposerModel,
    builder: (reveal: (String, Int) -> Unit) -> RowBuilder,
) {
    var rows by mutableStateOf(emptyList<ChatRow>())
        private set
    var loaded by mutableStateOf(false)
        private set
    var reachedStart by mutableStateOf(false)
        private set
    var pagesLoaded by mutableIntStateOf(0)
        private set
    var expandedRuns by mutableStateOf(emptySet<String>())
        private set
    val revealed = mutableStateMapOf<String, Set<Int>>()
    var focus by mutableStateOf<String?>(null)
        private set
    var target by mutableStateOf<String?>(null)
        private set
    var leftAt: ULong? = null
        private set
    var reachedEnd by mutableStateOf(false)
        private set
    private var loadingNewer = false
    private val builder = builder { key, secret ->
        revealed[key] = revealed[key].orEmpty() + secret
    }
    private val items = FollowedList<ChatRow?> {
        client.listBroken(if (rootId == null) ListKind.MESSAGES else ListKind.THREAD)
    }
    private var readUntilMs: ULong? = null
    private var loadingOlder = false
    private var seeking = false

    @Synchronized
    fun timelineChanged(changes: List<TimelineChange>) {
        if (!items.apply(changes.map { it.step(builder::build) })) {
            return
        }
        publish()
        loaded = true
    }

    @Synchronized
    fun readUntil(timestampMs: ULong) {
        readUntilMs = timestampMs
        publish()
    }

    fun historyLoaded(start: Boolean) {
        loadingOlder = false
        reachedStart = start
        loaded = true
        pagesLoaded += 1
        if (seeking) {
            jumpToUnread()
        }
    }

    fun loadOlder() {
        if (!loadingOlder && !reachedStart) {
            loadingOlder = true
            if (rootId == null) client.loadOlder() else client.thread(ThreadCommand.LoadOlder)
        }
    }

    fun jumpTo(eventId: String) {
        target = eventId
        if (message(eventId) == null && rootId == null) {
            restart(eventId)
            client.openAt(roomId, eventId)
        }
    }

    fun jumpToUnread() {
        val first = rows.firstOrNull { it is ChatRow.Text } as? ChatRow.Text ?: return
        seeking = first.unreadStart && !reachedStart
        if (seeking) {
            loadOlder()
        } else {
            target = rows.firstNotNullOfOrNull { row ->
                (row as? ChatRow.Text)?.takeIf { it.unreadStart }?.message?.id?.value
            }
        }
    }

    fun landed() {
        target = null
        leftAt = null
    }

    @Synchronized
    fun focused(eventId: String?) {
        if (eventId != focus) {
            restart(eventId)
        }
    }

    fun toNewest() {
        if (focus != null) {
            restart(null)
            client.openRoom(roomId)
        }
    }

    fun loadNewer() {
        if (focus != null && !loadingNewer && !reachedEnd && rows.isNotEmpty()) {
            loadingNewer = true
            client.loadNewer()
        }
    }

    fun newerLoaded(end: Boolean) {
        loadingNewer = false
        reachedEnd = end
        pagesLoaded += 1
    }

    @Synchronized
    private fun restart(eventId: String?) {
        focus = eventId
        leftAt = rows.firstNotNullOfOrNull { (it as? ChatRow.Text)?.message?.timestampMs }
        items.restart()
        rows = emptyList()
        loaded = false
        reachedStart = false
        reachedEnd = false
        loadingOlder = false
        loadingNewer = false
        seeking = false
    }

    fun toggleRun(head: String) {
        expandedRuns = if (head in expandedRuns) expandedRuns - head else expandedRuns + head
    }

    fun message(id: String): ChatRow.Text? =
        rows.firstOrNull { it is ChatRow.Text && it.message.id.value == id } as? ChatRow.Text

    private fun publish() {
        rows = arrange(items.items, readUntilMs)
    }
}
