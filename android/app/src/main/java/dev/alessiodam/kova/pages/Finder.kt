package dev.alessiodam.kova.pages

import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.Person
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.core.SpaceSummary

private const val MAX_RESULTS = 60
private const val EXACT = 4
private const val PREFIX = 3
private const val WORD = 2
private const val INSIDE = 1
private val Separators = charArrayOf(' ', '-', '_', '.', ':', '@', '#', '/')

enum class FoundKind { Room, Direct, Space, Person }

data class Found(
    val kind: FoundKind,
    val id: String,
    val title: String,
    val detail: String,
    val avatar: MediaRef? = null,
    val seed: String = id,
    val unread: String = "",
    val keys: List<String> = listOf(title),
)

fun findable(
    rooms: List<RoomSummary>,
    spaces: List<SpaceSummary>,
    people: List<Person>,
    nicknames: Map<String, String>,
): List<Found> {
    val homes = HashMap<String, String>()
    spaces.forEach { space -> space.rooms.forEach { homes.putIfAbsent(it, space.name) } }
    val known = HashSet<String>()
    return buildList {
        rooms.filter { !it.isSpace && !it.invited }.forEach { room ->
            val user = room.directUser
            val nickname = user?.let(nicknames::get)
            user?.let(known::add)
            val count = maxOf(room.unreadMentions, room.unreadMessages)
            add(
                Found(
                    if (room.isDirect) FoundKind.Direct else FoundKind.Room,
                    room.id,
                    nickname ?: room.name,
                    if (room.isDirect) user ?: room.name else homes[room.id] ?: "Home",
                    room.avatar,
                    user ?: room.id,
                    if (count > 0u) count.toString() else "",
                    listOfNotNull(room.name, nickname, user),
                ),
            )
        }
        spaces.forEach { add(Found(FoundKind.Space, it.id, it.name, "Space", it.avatar)) }
        people.filter { known.add(it.userId) }.forEach { person ->
            val nickname = nicknames[person.userId]
            add(
                Found(
                    FoundKind.Person,
                    person.userId,
                    nickname ?: person.name,
                    person.userId,
                    person.avatar,
                    keys = listOfNotNull(person.name, nickname, person.userId),
                ),
            )
        }
    }
}

fun find(entries: List<Found>, typed: String): List<Found> {
    val query = typed.trim()
    val kinds = when (query.firstOrNull()) {
        '#' -> setOf(FoundKind.Room)
        '@' -> setOf(FoundKind.Direct, FoundKind.Person)
        '*' -> setOf(FoundKind.Space)
        else -> null
    }
    val words = if (kinds == null) query else query.drop(1)
    return entries.filter { kinds == null || it.kind in kinds }
        .mapNotNull { entry ->
            val score = entry.keys.maxOf { score(it, words) }
            if (score > 0 || words.isEmpty()) entry to score else null
        }
        .sortedByDescending { it.second }
        .take(MAX_RESULTS)
        .map { it.first }
}

private fun score(key: String, query: String): Int = when {
    query.isEmpty() -> 0
    key.equals(query, true) -> EXACT
    key.startsWith(query, true) -> PREFIX
    key.split(*Separators).any { it.startsWith(query, true) } -> WORD
    key.contains(query, true) -> INSIDE
    else -> 0
}
