package dev.alessiodam.kova.state

import dev.alessiodam.kova.chat.localPart
import dev.alessiodam.kova.core.OwnProfile
import dev.alessiodam.kova.core.Presence
import dev.alessiodam.kova.core.ProfileCommand
import dev.alessiodam.kova.core.ProfileEvent
import dev.alessiodam.kova.rooms.OwnPerson

fun AppState.profileEvent(event: ProfileEvent) {
    when (event) {
        is ProfileEvent.Presence ->
            people.presenceChanged(event.value.associate { it.userId to it.presence })
        is ProfileEvent.Own -> {
            people.ownChanged(event.value)
            rooms.update { it.copy(own = ownPerson(event.value)) }
        }
        is ProfileEvent.OwnStatus -> {
            people.own?.let { people.ownChanged(it.copy(presence = event.presence, status = event.status)) }
            rooms.update { view ->
                view.copy(own = view.own?.copy(presence = event.presence, status = event.status))
            }
        }
        is ProfileEvent.Support -> people.support = event.value
        is ProfileEvent.Saved -> client.profile(ProfileCommand.LoadOwn)
        is ProfileEvent.Card -> people.cardLoaded(event.value)
        is ProfileEvent.Failed -> failed(event.value)
    }
}

fun AppState.nicknamesChanged(nicknames: Map<String, String>) {
    people.nicknames = nicknames
    reopenRoom()
}

fun AppState.ownPerson(own: OwnProfile) = OwnPerson(
    own.userId,
    own.name ?: localPart(own.userId),
    own.avatar,
    own.presence,
    own.status,
)
