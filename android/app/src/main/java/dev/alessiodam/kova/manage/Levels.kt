package dev.alessiodam.kova.manage

import dev.alessiodam.kova.core.CustomRole
import dev.alessiodam.kova.core.Permission
import dev.alessiodam.kova.core.Roles
import dev.alessiodam.kova.core.ServerAccess
import dev.alessiodam.kova.core.SpacePermission

const val ADMIN_LEVEL = 100L
const val MODERATOR_LEVEL = 50L
const val MEMBER_LEVEL = 0L
private const val EVERYONE = "*"

class Spread(val highest: Long, val mixed: Boolean)

fun Roles?.options(): List<Pair<Long, String>> =
    (listOf(ADMIN_LEVEL to "Admin", MODERATOR_LEVEL to "Moderator", MEMBER_LEVEL to "Member") +
        this?.custom.orEmpty().map { it.level to it.name })
        .sortedByDescending { it.first }

fun Roles?.levelAbove(level: Long): Long? = options().map { it.first }.filter { it > level }.minOrNull()

fun spreadOf(found: SpacePermission): Spread? = found.levels.maxOfOrNull { it.level }
    ?.let { Spread(it, found.level == null) }

fun roleProblem(name: String, level: String, known: List<CustomRole>): String? {
    val wanted = level.toLongOrNull()
    return when {
        name.isEmpty() -> "Give the role a name."
        wanted == null -> "The level must be a whole number."
        wanted !in 1L..99L -> "The level must be between 1 and 99."
        wanted == MODERATOR_LEVEL -> "Level 50 is already the Moderator role."
        known.any { it.level == wanted } -> "Another role already has this level."
        known.any { it.name.equals(name, ignoreCase = true) } ->
            "Another role already has this name."
        else -> null
    }
}

fun ServerAccess.forEveryone() = EVERYONE in allowed

fun ServerAccess.with(server: String, allow: Boolean, own: String): ServerAccess? {
    val wanted = server.trim().lowercase()
    if (wanted.isEmpty() || wanted.any { it in " /@#" }) {
        return null
    }
    return if (allow) {
        val before = if (forEveryone()) listOf(own) else allowed
        copy(allowed = (before + wanted).distinct())
    } else {
        copy(denied = (denied + wanted).distinct())
    }
}

fun ServerAccess.without(server: String, allow: Boolean) = if (allow) {
    copy(allowed = (allowed - server).ifEmpty { listOf(EVERYONE) })
} else {
    copy(denied = denied - server)
}

fun permissionText(permission: Permission, space: Boolean): Pair<String, String> =
    when (permission) {
        Permission.SEND_MESSAGES -> "Send messages" to
            if (space) "Write in every room of this space." else "Write messages and send files."
        Permission.MENTION_EVERYONE ->
            "Mention everyone" to "Notify the whole room with @room."
        Permission.PIN_MESSAGES -> "Pin messages" to
            if (space) "Pin and unpin in any room." else "Pin and unpin messages."
        Permission.REDACT_OTHERS -> "Delete messages" to "Remove messages from other people."
        Permission.INVITE -> "Invite people" to
            if (space) "Send invites to the space." else "Send invites to this room."
        Permission.KICK -> "Remove people" to
            if (space) "Kick people out of the space." else "Kick people out of this room."
        Permission.BAN -> "Ban people" to "Ban and unban people."
        Permission.CHANGE_SETTINGS -> if (space) {
            "Change space settings" to "Edit the name, topic and access."
        } else {
            "Change room settings" to "Edit the name, topic, access and encryption."
        }
        Permission.MANAGE_CHANNELS -> "Manage rooms" to "Create, move and remove rooms."
        Permission.MANAGE_ROLES -> "Manage roles" to "Change roles and these permissions."
        Permission.JOIN_CALLS -> "Join calls" to "Join voice and video calls."
    }

fun eventTitle(type: String): String? = when (type) {
    "m.room.name" -> "Name"
    "m.room.topic" -> "Topic"
    "m.room.avatar" -> "Image"
    "m.room.canonical_alias" -> "Main address"
    "m.room.join_rules" -> "Who can join"
    "m.room.history_visibility" -> "Who can read old messages"
    "m.room.power_levels" -> "Roles and permissions"
    "m.room.encryption" -> "Encryption"
    "m.room.server_acl" -> "Blocked homeservers"
    "m.room.tombstone" -> "Upgrades"
    "m.room.pinned_events" -> "Pinned messages"
    "m.space.child" -> "Rooms of the space"
    "m.reaction" -> "Reactions"
    "m.room.redaction" -> "Deleting messages"
    else -> null
}
