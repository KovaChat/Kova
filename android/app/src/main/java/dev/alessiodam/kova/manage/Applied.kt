package dev.alessiodam.kova.manage

import dev.alessiodam.kova.core.EventLevel
import dev.alessiodam.kova.core.EventLevels
import dev.alessiodam.kova.core.LevelSlot
import dev.alessiodam.kova.core.Permission
import dev.alessiodam.kova.core.Roles
import dev.alessiodam.kova.core.RoomSettings
import dev.alessiodam.kova.core.ServerMember
import dev.alessiodam.kova.core.SettingsUpdate

fun RoomSettings.with(update: SettingsUpdate) = copy(
    name = update.name,
    topic = update.topic,
    access = update.access,
    allowedSpaces = update.allowedSpaces,
    encrypted = update.encrypted,
    history = update.history,
    guests = update.guests ?: guests,
)

fun Roles.with(permission: Permission, level: Long) = copy(
    permissions = permissions.map {
        if (it.permission == permission) it.copy(level = level) else it
    },
)

fun EventLevels.with(slot: LevelSlot, level: Long?): EventLevels = when (slot) {
    LevelSlot.Messages -> copy(messages = level ?: messages)
    LevelSlot.State -> copy(state = level ?: state)
    LevelSlot.Members -> copy(members = level ?: members)
    is LevelSlot.Event -> copy(
        events = events.filter { it.event != slot.value } +
            listOfNotNull(level?.let { EventLevel(slot.value, it) }),
    )
}

fun List<ServerMember>.with(person: ServerMember, level: Long) =
    filter { it.userId != person.userId } +
        listOf(person.copy(powerLevel = level)).filter { level != MEMBER_LEVEL }
