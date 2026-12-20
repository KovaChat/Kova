package dev.alessiodam.kova.search

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Test

class QueryTest {
    @Test
    fun filtersAndWordsAreToldApart() {
        val typed = "Lunch from:@bob:localhost in:#General has:image has:LINK " +
            "before:2026-12-01 after:never Plan"
        val expected = Query(
            terms = listOf("lunch", "after:never", "plan"),
            from = listOf("bob:localhost"),
            rooms = listOf("General"),
            hasImage = true,
            hasLink = true,
            before = LocalDate.of(2026, 12, 1),
        )
        assertEquals(expected, parseQuery(typed))
    }

    @Test
    fun quotesKeepWordsTogetherAndUnfinishedFiltersAreIgnored() {
        val query = parseQuery("in:\"Old Workshop\" \"lunch plans\" from:")
        assertEquals(Query(listOf("lunch plans"), rooms = listOf("Old Workshop")), query)
        assertEquals(true, parseQuery("  has: ").isEmpty)
    }
}
