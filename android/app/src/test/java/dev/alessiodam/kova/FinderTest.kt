package dev.alessiodam.kova

import dev.alessiodam.kova.core.Person
import dev.alessiodam.kova.core.SpaceSummary
import dev.alessiodam.kova.pages.find
import dev.alessiodam.kova.pages.findable
import org.junit.Assert.assertEquals
import org.junit.Test

class FinderTest {
    private val entries = findable(
        listOf(sampleRoom("old workshop"), sampleRoom("workshop"), sampleRoom("bob", true)),
        listOf(SpaceSummary("space", "Workshops", null, listOf("workshop"))),
        listOf(Person("@bob:localhost", "Bob", null), Person("@eve:x", "Eve", null)),
        mapOf("@eve:x" to "Workmate"),
    )

    @Test
    fun betterMatchesComeFirstAndPeopleYouTalkToShowOnce() {
        assertEquals(
            listOf("workshop", "Workshops", "Workmate", "old workshop"),
            find(entries, "work").map { it.title },
        )
        assertEquals(listOf("bob"), find(entries, "@bob").map { it.title })
        assertEquals(listOf("Workshops"), find(entries, "*").map { it.title })
    }
}
