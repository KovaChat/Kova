package dev.alessiodam.kova.state

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.Channel
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.ExploreCommand
import dev.alessiodam.kova.core.ListKind
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.core.NotificationMode
import dev.alessiodam.kova.core.NotificationRules
import dev.alessiodam.kova.core.RoomChange
import dev.alessiodam.kova.core.RoomPreview
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.core.SpaceSummary
import dev.alessiodam.kova.rooms.Arriving
import dev.alessiodam.kova.rooms.NavigationInput
import dev.alessiodam.kova.rooms.RailPlace
import dev.alessiodam.kova.rooms.RoomsView
import dev.alessiodam.kova.rooms.navigation
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel as Signal
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Stable
class RoomsModel(
    private val client: ClientInterface,
    private val people: PeopleModel,
    private val preferences: Preferences,
    scope: CoroutineScope,
) {
    var view by mutableStateOf(RoomsView(loading = true))
        private set
    var all by mutableStateOf(emptyList<RoomSummary>())
        private set
    var spaces = emptyList<SpaceSummary>()
        private set
    private val rooms = FollowedList<RoomSummary> { client.listBroken(ListKind.ROOMS) }
    private val channels = HashMap<String, List<Channel>>()
    private val spaceNames = HashMap<String, String?>()
    private val namesAsked = HashSet<String>()
    private var muted = emptySet<String>()
    private var offering = emptySet<String>()
    private val changed = Signal<Unit>(Signal.CONFLATED)

    private val worker = scope.launch {
        for (change in changed) {
            rebuild()
        }
    }

    fun close() = worker.cancel()

    fun refresh() = changed.trySend(Unit)

    fun channelsOf(spaceId: String) = channels[spaceId].orEmpty()

    fun room(id: String) = all.firstOrNull { it.id == id }

    fun rights(id: String) = room(id)?.rights

    fun mayArrange(spaceId: String, id: String): Boolean {
        val parent = channelsOf(spaceId).firstOrNull { it.id == id }?.parent ?: spaceId
        return rights(parent).allows(RoomRights::manageRooms)
    }

    fun directWith(userId: String) = all.firstOrNull { it.directUser == userId }

    fun roomsChanged(changes: List<RoomChange>) {
        if (!rooms.apply(changes.map(RoomChange::step))) {
            return
        }
        all = rooms.items.toList()
        changed.trySend(Unit)
    }

    fun loaded() {
        view = view.copy(loading = false)
    }

    fun spacesChanged(found: List<SpaceSummary>) {
        spaces = found
        if (view.space != null && found.none { it.id == view.space }) {
            view = view.copy(place = RailPlace.Direct)
        }
        changed.trySend(Unit)
    }

    fun channelsChanged(spaceId: String, found: List<Channel>) {
        channels[spaceId] = found
        changed.trySend(Unit)
    }

    fun rulesChanged(rules: NotificationRules) {
        muted = rules.rooms.filterValues { it == NotificationMode.MUTE }.keys +
            rules.mutedUntil.keys
        changed.trySend(Unit)
    }

    fun isMuted(id: String) = id in muted

    fun offersChanged(users: Set<String>) {
        offering = users
        changed.trySend(Unit)
    }

    fun spaceNamed(id: String, name: String?) {
        spaceNames[id] = name
        changed.trySend(Unit)
    }

    fun update(change: (RoomsView) -> RoomsView) {
        view = change(view)
    }

    fun select(place: RailPlace) {
        if (place == view.place) {
            return
        }
        view = view.copy(place = place)
        place.space?.let(client::loadChannels)
        changed.trySend(Unit)
    }

    fun join(id: String) {
        view = view.copy(joining = view.joining + id)
        client.changeMembership(MembershipChange.Join(id))
    }

    fun joinAddress(address: String) {
        view = view.copy(joining = view.joining + address)
        client.changeMembership(MembershipChange.JoinAddress(address))
    }

    fun find(address: String): String? =
        all.firstOrNull { it.id == address || it.address == address }?.id
            ?: spaces.firstOrNull { it.id == address }?.id

    fun previewed(address: String, preview: RoomPreview) {
        if (address in view.joining && preview.isSpace) {
            val found = Arriving(address, preview.name, preview.avatar)
            view = view.copy(arriving = view.arriving.filter { it.address != address } + found)
        }
    }

    fun joinFinished(ids: Set<String>) {
        view = view.copy(
            joining = view.joining - ids,
            arriving = view.arriving.filter { it.address !in ids },
        )
        view.space?.let(client::loadChannels)
    }

    private suspend fun rebuild() {
        val place = view.place
        val input = NavigationInput(
            all.map { if (it.directUser in offering) it.copy(markedUnread = true) else it },
            spaces,
            place.space?.let(channels::get).orEmpty(),
            place,
            showUnjoined = preferences.now.showUnjoinedRooms,
            hideMuted = preferences.now.hideMutedRooms,
            muted = muted,
            spaceNames = spaceNames.toMap(),
            offeredByDevice = people.userId in offering,
        )
        val built = withContext(Dispatchers.Default) { navigation(input) }
        if (view.place == place) {
            view = view.copy(navigation = built)
        }
        if (view.place == RailPlace.Rooms && built.rail.none { it.place == RailPlace.Rooms }) {
            select(RailPlace.Direct)
        }
        built.unnamed.filter { namesAsked.add(it.id) }
            .forEach { client.explore(ExploreCommand.SpaceName(it.id, it.via)) }
        people.watch("rooms", all.mapNotNullTo(HashSet()) { it.directUser })
    }
}
