package dev.alessiodam.kova.search

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.SearchAnswer
import dev.alessiodam.kova.core.SearchHit
import dev.alessiodam.kova.core.SearchRequest
import dev.alessiodam.kova.members.nextRequestId
import dev.alessiodam.kova.state.PeopleModel
import dev.alessiodam.kova.state.RoomsModel
import java.time.LocalDate
import java.time.ZoneId

enum class SearchScope(val label: String) {
    Room("This room"),
    Space("This space"),
    All("All rooms"),
}

@Stable
class SearchModel(
    private val client: ClientInterface,
    private val rooms: RoomsModel,
    private val people: PeopleModel,
    private val roomId: String,
) {
    var hits by mutableStateOf(emptyList<SearchHit>())
        private set
    var highlights by mutableStateOf(emptyList<String>())
        private set
    var more by mutableStateOf(false)
        private set
    var loading by mutableStateOf(false)
        private set
    var problem by mutableStateOf<String?>(null)
        private set
    private var request = 0uL

    fun search(query: Query, scope: SearchScope) {
        stop()
        hits = emptyList()
        more = false
        problem = null
        if (query.isEmpty) {
            return
        }
        val wanted = if (query.rooms.isEmpty()) {
            roomsIn(scope)
        } else {
            query.rooms.map { name ->
                named(name) ?: run {
                    problem = "There is no room called $name."
                    return
                }
            }
        }
        request = nextRequestId()
        loading = true
        client.search(
            SearchRequest(
                request,
                query.terms,
                wanted,
                query.from.map(::userNamed),
                query.hasImage,
                query.hasFile,
                query.hasLink,
                query.before?.let(::start),
                query.after?.plusDays(1)?.let(::start),
            ),
        )
    }

    fun loadMore() {
        if (more && !loading) {
            loading = true
            client.searchMore()
        }
    }

    fun stop() {
        if (request != 0uL) {
            request = 0uL
            loading = false
            client.stopSearch()
        }
    }

    fun loaded(id: ULong, answer: SearchAnswer) {
        if (id != request) {
            return
        }
        loading = false
        when (answer) {
            is SearchAnswer.Loaded -> {
                hits = hits + answer.value.hits
                highlights = answer.value.highlights
                more = answer.value.more
            }
            is SearchAnswer.Failed -> problem = answer.problem.message
        }
    }

    private fun roomsIn(scope: SearchScope): List<String> {
        val joined = rooms.all.filter { !it.isSpace && !it.invited }.map { it.id }
        val space = rooms.spaces.firstOrNull { it.id == rooms.view.space }
        return when {
            scope == SearchScope.Room -> listOf(roomId)
            scope == SearchScope.Space && space != null -> joined.filter { it in space.rooms }
            else -> joined
        }
    }

    private fun named(name: String): String? = rooms.all
        .filter { !it.isSpace && !it.invited }
        .firstOrNull { room ->
            val shown = room.directUser?.let { people.name(it, room.name) } ?: room.name
            room.name.equals(name, true) || shown.equals(name, true)
        }?.id

    private fun userNamed(name: String): String = when {
        ':' in name -> "@$name"
        else -> "@$name:${people.userId.substringAfter(':')}"
    }

    private fun start(day: LocalDate) =
        day.atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli().toULong()
}
