package dev.alessiodam.kova.chat

import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.font.FontFamily
import dev.alessiodam.kova.blockOf
import dev.alessiodam.kova.chat.text.TextPart
import dev.alessiodam.kova.chat.text.TextPreparer
import dev.alessiodam.kova.core.BlockKind
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.Notice
import dev.alessiodam.kova.core.Reply
import dev.alessiodam.kova.core.RichText
import dev.alessiodam.kova.core.StateChange
import dev.alessiodam.kova.core.TimelineItem
import dev.alessiodam.kova.core.Token
import dev.alessiodam.kova.core.TokenKind
import dev.alessiodam.kova.core.Verb
import dev.alessiodam.kova.richOf
import dev.alessiodam.kova.sampleMessage
import dev.alessiodam.kova.spanOf
import dev.alessiodam.kova.styleOf
import dev.alessiodam.kova.theme.Palette
import java.time.LocalDate
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Test

class ChatRowsTest {
    private val clock = Clock(ZoneOffset.UTC, true)
    private val texts = TextPreparer(FontFamily.Monospace)
    private val words = NoticeWords({ it.subjectName }) { change ->
        when (change) {
            StateChange.Joined -> Verb("joined", "joined")
            StateChange.Left -> Verb("left", "left")
            else -> null
        }
    }
    private val builder = RowBuilder(clock, texts, { _, _ -> }, words = words)

    private fun rows(vararg items: TimelineItem, readUntil: ULong? = null) =
        arrange(items.map(builder::build), readUntil)

    private fun item(message: Message) = TimelineItem.Message(message)

    private fun starts(rows: List<ChatRow>) =
        rows.filterIsInstance<ChatRow.Text>().map { it.start }

    @Test
    fun messagesGroupBySenderWithinFiveMinutesUnlessReplying() {
        val reply = sampleMessage("e", "Bob", 13).copy(reply = Reply("a", null, null, null))
        val rows = rows(
            TimelineItem.DayDivider(1_797_000_000_000uL),
            item(sampleMessage("a", "Alice", 0)),
            item(sampleMessage("b", "Alice", 5)),
            TimelineItem.Hidden,
            item(sampleMessage("c", "Bob", 6)),
            item(sampleMessage("d", "Bob", 12)),
            item(reply),
        )
        assertEquals(
            listOf(Start.Day, Start.Same, Start.Group, Start.Group, Start.Group),
            starts(rows),
        )
    }

    @Test
    fun theUnreadLineSitsBeforeTheFirstMessageAfterTheReadMark() {
        val first = sampleMessage("a", "Bob", 0)
        val rows = rows(
            item(first),
            item(sampleMessage("b", "Bob", 1)),
            item(sampleMessage("c", "Bob", 2)),
            readUntil = first.timestampMs,
        )
        val unread = rows.filterIsInstance<ChatRow.Text>().map { it.unreadStart }
        assertEquals(listOf(false, true, false), unread)
        assertEquals(listOf(Start.Group, Start.Group, Start.Same), starts(rows))
    }

    @Test
    fun runsOfMemberChangesFoldIntoOneSentence() {
        fun notice(name: String, change: StateChange) =
            TimelineItem.Notice(Notice(name, name, name, name, 5uL, change))
        val rows = rows(
            notice("Bob", StateChange.Joined),
            notice("Mira", StateChange.Joined),
            notice("Eve", StateChange.Joined),
            notice("Bob", StateChange.Left),
            notice("Bob", StateChange.Encrypted),
        ).filterIsInstance<ChatRow.Change>()
        assertEquals("Bob and 2 others joined, Bob left", rows[0].run?.summary)
        assertEquals(listOf(4, 4, 4, 4, null), rows.map { it.run?.size })
        assertEquals(rows.size, rows.map { it.key }.distinct().size)
    }

    @Test
    fun dayLabelsNameRecentDaysAndAddOldYears() {
        val today = LocalDate.of(2026, 12, 13)
        fun label(day: LocalDate): String {
            val start = day.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
            return clock.day(start.toULong(), today)
        }
        assertEquals("Today", label(today))
        assertEquals("Yesterday", label(today.minusDays(1)))
        assertEquals("11 December", label(today.minusDays(2)))
        assertEquals("11 December 2025", label(today.minusDays(2).minusYears(1)))
    }

    @Test
    fun codeColorsSitOnTheirWords() {
        val number = Token(6u, 7u, TokenKind.NUMBER)
        val code = blockOf(BlockKind.CODE, spanOf("\u274c x = 1"), tokens = listOf(number))
        val prepared = TextPreparer(FontFamily.Monospace).prepare(RichText(listOf(code), false)) {}
        val text = (prepared.parts.single() as TextPart.Plain).passage.shown(emptySet())
        val colored = text.spanStyles.single { it.item.color == Palette.Idle }
        assertEquals("1", text.substring(colored.start, colored.end))
    }

    @Test
    fun onlyTappedSpoilersAreShownAndMentionsUseNicknames() {
        val secret = styleOf(spoiler = true)
        val rich = richOf(
            spanOf("one", secret),
            spanOf(" and "),
            spanOf("two", secret),
            spanOf("Bob", link = "https://matrix.to/#/@bob:x"),
        )
        val nicknames = mapOf("@bob:x" to "Bobby")
        val prepared = TextPreparer(FontFamily.Monospace, nicknames).prepare(rich) {}
        val passage = (prepared.parts.single() as TextPart.Plain).passage
        fun secrets(revealed: Set<Int>) = passage.shown(revealed).let { text ->
            text.getLinkAnnotations(0, text.length).filter { range ->
                range.item is LinkAnnotation.Clickable
            }.map { text.substring(it.start, it.end) }
        }
        assertEquals("one and two@Bobby", passage.shown(emptySet()).text)
        assertEquals(listOf("one", "two"), secrets(emptySet()))
        assertEquals(listOf("two"), secrets(setOf(0)))
    }
}
