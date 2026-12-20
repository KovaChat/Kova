package dev.alessiodam.kova.search

import java.time.LocalDate
import java.time.format.DateTimeParseException

private val Filters = setOf("from", "in", "has", "before", "after")

data class Query(
    val terms: List<String> = emptyList(),
    val from: List<String> = emptyList(),
    val rooms: List<String> = emptyList(),
    val hasImage: Boolean = false,
    val hasFile: Boolean = false,
    val hasLink: Boolean = false,
    val before: LocalDate? = null,
    val after: LocalDate? = null,
) {
    val isEmpty get() = this == Query()
}

fun parseQuery(input: String): Query = words(input).fold(Query()) { query, word ->
    query.filteredBy(word) ?: query.copy(terms = query.terms + word.lowercase())
}

private fun Query.filteredBy(word: String): Query? {
    val key = word.substringBefore(':', "").lowercase()
    val value = word.substringAfter(':')
    if (key !in Filters) {
        return null
    }
    if (value.isEmpty()) {
        return this
    }
    return when (key) {
        "from" -> copy(from = from + value.trimStart('@'))
        "in" -> copy(rooms = rooms + value.trimStart('#'))
        "before" -> date(value)?.let { copy(before = it) }
        "after" -> date(value)?.let { copy(after = it) }
        else -> when (value.lowercase()) {
            "image" -> copy(hasImage = true)
            "file" -> copy(hasFile = true)
            "link" -> copy(hasLink = true)
            else -> null
        }
    }
}

private fun date(value: String): LocalDate? = try {
    LocalDate.parse(value)
} catch (_: DateTimeParseException) {
    null
}

private fun words(input: String): List<String> {
    val words = mutableListOf<String>()
    val word = StringBuilder()
    var quoted = false
    input.forEach { letter ->
        when {
            letter == '"' -> quoted = !quoted
            letter.isWhitespace() && !quoted -> {
                words += word.toString()
                word.clear()
            }
            else -> word.append(letter)
        }
    }
    words += word.toString()
    return words.filter { it.isNotEmpty() }
}
