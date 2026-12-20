package dev.alessiodam.kova.pages

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.DirectoryAnswer
import dev.alessiodam.kova.core.DirectoryQuery
import dev.alessiodam.kova.core.ExploreCommand
import dev.alessiodam.kova.core.ExploreEvent
import dev.alessiodam.kova.core.FoundAnswer
import dev.alessiodam.kova.core.Network
import dev.alessiodam.kova.core.NetworksAnswer
import dev.alessiodam.kova.core.PeopleAnswer
import dev.alessiodam.kova.core.Person
import dev.alessiodam.kova.core.PublicRoom
import dev.alessiodam.kova.core.RoomsAnswer
import dev.alessiodam.kova.members.nextRequestId

@Stable
class Directory(private val client: ClientInterface) {
    var known by mutableStateOf(emptyList<Person>())
    var rooms by mutableStateOf(emptyList<PublicRoom>())
        private set
    var loading by mutableStateOf(false)
        private set
    var problem by mutableStateOf<String?>(null)
        private set
    var inside by mutableStateOf<List<PublicRoom>?>(null)
        private set
    var ignored by mutableStateOf(emptyList<Person>())
        private set
    var networks by mutableStateOf(emptyList<Network>())
        private set
    var onNetwork by mutableStateOf<FoundAnswer?>(null)
        private set
    var searchingNetwork by mutableStateOf(false)
        private set
    private var networkRequest = 0uL
    private var people by mutableStateOf(0uL to emptyList<Person>())
    private var query: DirectoryQuery? = null
    private var request = 0uL
    private var next: String? = null
    private var space: String? = null

    fun found(id: ULong) = if (people.first == id) people.second else emptyList()

    fun search(text: String, server: String?, spacesOnly: Boolean, network: String?) {
        val wanted = DirectoryQuery(server, text, spacesOnly, null, network)
        query = wanted
        rooms = emptyList()
        ask(wanted)
    }

    fun findOnNetwork(id: ULong) {
        networkRequest = id
        onNetwork = null
        searchingNetwork = true
    }

    fun loadMore() {
        val since = next
        val current = query
        if (since != null && current != null && !loading) {
            ask(current.copy(since = since))
        }
    }

    fun look(spaceId: String) {
        space = spaceId
        inside = null
        client.explore(ExploreCommand.Preview(spaceId))
    }

    fun handle(event: ExploreEvent) {
        when (event) {
            is ExploreEvent.Page -> if (event.id == request) pageLoaded(event.page)
            is ExploreEvent.People -> {
                val loaded = (event.people as? PeopleAnswer.Loaded)?.value
                people = event.id to loaded.orEmpty()
            }
            is ExploreEvent.Preview -> if (event.spaceId == space) {
                inside = (event.rooms as? RoomsAnswer.Loaded)?.value.orEmpty()
            }
            is ExploreEvent.Networks ->
                networks = (event.value as? NetworksAnswer.Loaded)?.value.orEmpty()
            is ExploreEvent.FoundOnNetwork -> if (event.id == networkRequest) {
                searchingNetwork = false
                onNetwork = event.found
            }
            is ExploreEvent.Ignored -> ignored = event.value
            else -> Unit
        }
    }

    private fun ask(wanted: DirectoryQuery) {
        request = nextRequestId()
        loading = true
        problem = null
        client.explore(ExploreCommand.Search(request, wanted))
    }

    private fun pageLoaded(page: DirectoryAnswer) {
        loading = false
        when (page) {
            is DirectoryAnswer.Loaded -> {
                rooms = (rooms + page.value.rooms).distinctBy { it.id }
                next = page.value.next
            }
            is DirectoryAnswer.Failed -> {
                next = null
                problem = query?.server?.let {
                    "Couldn't load rooms from $it. Check the name and try again."
                } ?: page.problem.reason
                    ?: "Couldn't load the room directory. Try again in a moment."
            }
        }
    }
}

fun joinAddress(room: PublicRoom, server: String?): String {
    val via = server ?: room.id.substringAfter(':', "")
    return room.alias ?: if (via.isEmpty()) {
        room.id
    } else {
        "https://matrix.to/#/${room.id}?via=$via"
    }
}
