package dev.alessiodam.kova.chat

import dev.alessiodam.kova.chat.text.TextPreparer
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.Notice
import dev.alessiodam.kova.core.RichText
import dev.alessiodam.kova.core.SendState
import dev.alessiodam.kova.core.TimelineItem
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

private const val GROUP_WINDOW_MS = 300_000uL

class Clock(private val zone: ZoneId, twentyFourHours: Boolean) {
    private val time =
        DateTimeFormatter.ofPattern(if (twentyFourHours) "HH:mm" else "h:mm a", Locale.ENGLISH)
    private val shortDay = DateTimeFormatter.ofPattern("d MMM", Locale.ENGLISH)
    private val day = DateTimeFormatter.ofPattern("d MMMM", Locale.ENGLISH)
    private val dayWithYear = DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)

    fun time(timestampMs: ULong): String = time.format(at(timestampMs))

    fun moment(timestampMs: ULong): String =
        shortDay.format(at(timestampMs)) + " " + time(timestampMs)

    fun time(moment: ZonedDateTime): String = time.format(moment)

    fun day(timestampMs: ULong, today: LocalDate = LocalDate.now(zone)): String {
        val date = at(timestampMs).toLocalDate()
        return when {
            date == today -> "Today"
            date == today.minusDays(1) -> "Yesterday"
            date.year == today.year -> day.format(date)
            else -> dayWithYear.format(date)
        }
    }

    private fun at(timestampMs: ULong) =
        Instant.ofEpochMilli(timestampMs.toLong()).atZone(zone)
}

class RowBuilder(
    private val clock: Clock,
    private val texts: TextPreparer,
    private val onReveal: (String, Int) -> Unit,
    private val nicknames: Map<String, String> = emptyMap(),
    private val words: NoticeWords = NoticeWords(),
) {
    fun build(item: TimelineItem): ChatRow? = when (item) {
        is TimelineItem.DayDivider ->
            ChatRow.Day("day ${item.timestampMs}", clock.day(item.timestampMs))
        is TimelineItem.Message -> message(item.value)
        is TimelineItem.Notice -> notice(item.value)
        TimelineItem.Hidden -> null
    }

    private fun message(message: Message): ChatRow {
        val key = message.id.value
        val rich = richText(message.body)
        return ChatRow.Text(
            message,
            key,
            clock.time(message.timestampMs),
            rich?.let { texts.prepare(it) { secret -> onReveal(key, secret) } },
        )
    }

    private fun notice(notice: Notice): ChatRow {
        val shown = named(notice, nicknames)
        val sentence = words.sentence(shown)
        return ChatRow.Change(
            "${notice.timestampMs} ${notice.subjectId} $sentence",
            noticeIcon(notice.change),
            sentence,
            clock.time(notice.timestampMs),
            words.verb(notice.change),
            shown.subjectName,
        )
    }
}

private fun richText(body: MessageBody): RichText? = when (body) {
    is MessageBody.Text -> body.rich
    is MessageBody.Image -> body.value.caption
    is MessageBody.Video -> body.value.caption
    is MessageBody.Audio -> body.value.caption
    is MessageBody.File -> body.value.caption
    is MessageBody.Gallery -> body.value.caption
    else -> null
}

data class Turn(val senderId: String, val atMs: ULong) {
    constructor(message: Message) : this(message.senderId, message.timestampMs)

    fun continuesWith(next: Turn) = senderId == next.senderId &&
        (next.atMs <= atMs || next.atMs - atMs <= GROUP_WINDOW_MS)
}

fun arrange(rows: List<ChatRow?>, readUntilMs: ULong?): List<ChatRow> {
    val shown = rows.filterNotNull()
    val unread = readUntilMs?.let { firstUnread(shown, it) }
    val lastOwn = shown.indexOfLast { it is ChatRow.Text && it.message.own }
    val lastRead = shown.indexOfLast { it is ChatRow.Text && it.message.readBy.isNotEmpty() }
    val used = HashMap<String, Int>(shown.size)
    val arranged = ArrayList<ChatRow>(shown.size)
    shown.forEachIndexed { index, row ->
        val key = row.unique(used)
        arranged += when (row) {
            is ChatRow.Day -> row.copy(key = key)
            is ChatRow.Change -> row.copy(key = key)
            is ChatRow.Text -> row.copy(
                key = key,
                start = start(shown, index, row, index == unread),
                unreadStart = index == unread,
                readByOthers = row.message.own && index <= lastRead,
                lastOwn = index == lastOwn && row.message.state == SendState.SENT,
            )
        }
    }
    joinAlbums(arranged)
    return foldRuns(arranged)
}

private fun ChatRow.unique(used: HashMap<String, Int>): String {
    val count = used.merge(key, 1, Int::plus) ?: 1
    return if (count == 1) key else "$key #$count"
}

private fun start(rows: List<ChatRow>, index: Int, row: ChatRow.Text, unread: Boolean): Start {
    val before = rows.getOrNull(index - 1)
    val previous = (before as? ChatRow.Text)?.message
    val message = row.message
    val groups = previous != null &&
        !unread &&
        message.reply == null &&
        Turn(previous).continuesWith(Turn(message))
    return when {
        groups -> Start.Same
        before is ChatRow.Day -> Start.Day
        else -> Start.Group
    }
}

private fun firstUnread(rows: List<ChatRow>, readUntilMs: ULong): Int? {
    var first: Int? = null
    rows.forEachIndexed { index, row ->
        if (row is ChatRow.Text) {
            when {
                row.message.own || row.message.timestampMs <= readUntilMs -> first = null
                first == null -> first = index
            }
        }
    }
    return first
}

private fun foldRuns(rows: MutableList<ChatRow>): List<ChatRow> {
    var index = 0
    while (index < rows.size) {
        var end = index
        while (end < rows.size && (rows[end] as? ChatRow.Change)?.verb != null) {
            end += 1
        }
        if (end - index > 1) {
            val changes = rows.subList(index, end).filterIsInstance<ChatRow.Change>()
            val text = summary(changes.mapNotNull { row -> row.verb?.let { row.subject to it } })
            val run = Run(changes.last().key, text, changes.size)
            changes.forEachIndexed { offset, row -> rows[index + offset] = row.copy(run = run) }
        }
        index = maxOf(end, index + 1)
    }
    return rows
}
