package dev.alessiodam.kova.pages

import dev.alessiodam.kova.core.InboxChange
import dev.alessiodam.kova.core.InboxEntry
import dev.alessiodam.kova.core.InboxReason
import org.junit.Assert.assertEquals
import org.junit.Test

private fun entry(id: String, room: String, time: ULong, read: Boolean = true) =
    InboxEntry(room, room, id, null, "@mara:localhost", "Mara", null, id, time, InboxReason.Reply, read)

class InboxTest {
    @Test
    fun neighboringEntriesOfARoomShareABlock() {
        val entries = listOf(
            entry("e", "design", 24uL),
            entry("d", "design", 23uL, read = false),
            entry("c", "trip", 22uL),
            entry("b", "design", 21uL),
            entry("a", "design", 11uL),
        )
        val shown = inboxRows(entries) { "day ${it / 10uL}" }.map {
            when (it) {
                is InboxRow.Day -> it.label
                is InboxRow.Room -> if (it.unread) "${it.name} unread" else it.name
                is InboxRow.Entry -> it.entry.eventId
            }
        }
        assertEquals(
            listOf("day 2", "design unread", "e", "d", "trip", "c", "design", "b", "day 1", "design", "a"),
            shown,
        )
    }

    @Test
    fun headingsKeepTheirKeysWhenAnEntryArrivesOnTop() {
        val before = listOf(entry("a", "design", 1uL))
        val keys = { entries: List<InboxEntry> -> inboxRows(entries) { "Today" }.map { it.key } }
        val after = before.with(InboxChange.Added(entry("b", "design", 2uL)))
        assertEquals(keys(before), keys(after) - "b")
    }

    @Test
    fun changesKeepTheNewestFirst() {
        val start = listOf(entry("c", "r", 30uL), entry("a", "r", 10uL, read = false))
        val changes = listOf(
            InboxChange.Added(entry("b", "r", 20uL)),
            InboxChange.Added(entry("0", "r", 5uL)),
            InboxChange.Added(entry("c2", "r", 30uL)),
            InboxChange.Updated(entry("a", "r", 10uL)),
            InboxChange.Removed("b"),
            InboxChange.Added(entry("c", "r", 30uL)),
        )
        val end = changes.fold(start) { entries, change -> entries.with(change) }
        assertEquals(listOf("c", "c2", "a", "0"), end.map { it.eventId })
        assertEquals(true, end.first { it.eventId == "a" }.read)
    }

    @Test
    fun theNameIsOnlyAReasonWhenTheTextDoesNotShowIt() {
        assertEquals("Mentions you", reasonText(InboxReason.Mention, nameShown = false))
        assertEquals(null, reasonText(InboxReason.Mention, nameShown = true))
        assertEquals(listOf("server"), markedWords(InboxReason.Keyword("a*server?"), emptyList()))
    }
}
