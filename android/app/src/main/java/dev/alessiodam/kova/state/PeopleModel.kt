package dev.alessiodam.kova.state

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.OwnProfile
import dev.alessiodam.kova.core.PresenceInfo
import dev.alessiodam.kova.core.ProfileCommand
import dev.alessiodam.kova.core.ProfileSupport
import dev.alessiodam.kova.core.UserCard
import dev.alessiodam.kova.settings.ProfileEditor

val LocalPeople = staticCompositionLocalOf<PeopleModel?> { null }

@Stable
class PeopleModel(private val client: ClientInterface, val userId: String) {
    var presence by mutableStateOf(emptyMap<String, PresenceInfo>())
        private set
    var nicknames by mutableStateOf(emptyMap<String, String>())
    var ignored by mutableStateOf(emptySet<String>())
    var card by mutableStateOf<UserCard?>(null)
        private set
    var support by mutableStateOf<ProfileSupport?>(null)
    var own by mutableStateOf<OwnProfile?>(null)
        private set
    val editor = ProfileEditor()
    private val watched = HashMap<String, Set<String>>()

    fun ownChanged(profile: OwnProfile) {
        own = profile
        editor.fill(profile)
    }

    fun presenceChanged(people: Map<String, PresenceInfo>) {
        presence = presence + people
    }

    fun watch(place: String, people: Set<String>) {
        if (watched[place].orEmpty() != people) {
            watched[place] = people
            client.profile(ProfileCommand.WatchPresence(watched.values.flatten().distinct()))
        }
    }

    fun openCard(userId: String, roomId: String?, spaceId: String?) {
        card = null
        client.profile(ProfileCommand.LoadCard(userId, roomId, spaceId))
    }

    fun cardLoaded(loaded: UserCard) {
        card = loaded
    }

    fun name(userId: String, given: String) = nicknames[userId] ?: given
}

@Composable
fun shownName(userId: String, given: String): String =
    LocalPeople.current?.name(userId, given) ?: given
