package dev.alessiodam.kova.state

import dev.alessiodam.kova.core.RoomRights

private val CommandRights = mapOf(
    "poll" to RoomRights::sendPolls,
    "topic" to RoomRights::setTopic,
    "invite" to RoomRights::invite,
    "kick" to RoomRights::kick,
    "ban" to RoomRights::ban,
    "unban" to RoomRights::unban,
)

fun RoomRights?.allows(right: (RoomRights) -> Boolean) = this == null || right(this)

fun RoomRights?.allowsCommand(name: String) = CommandRights[name]?.let { allows(it) } != false
