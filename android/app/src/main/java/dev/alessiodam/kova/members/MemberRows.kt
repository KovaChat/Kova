package dev.alessiodam.kova.members

import androidx.compose.runtime.Immutable
import dev.alessiodam.kova.core.Member
import dev.alessiodam.kova.core.Presence
import dev.alessiodam.kova.core.PresenceInfo
import dev.alessiodam.kova.core.Roles

@Immutable
sealed interface MemberRow {
    data class Group(val title: String, val count: Int) : MemberRow
    data class Person(val member: Member, val name: String) : MemberRow
}

fun memberRows(
    members: List<Member>,
    presence: Map<String, PresenceInfo>,
    nicknames: Map<String, String>,
    query: String,
    roleName: (Long) -> String,
): List<MemberRow> {
    val wanted = query.trim()
    val found = members.map { MemberRow.Person(it, nicknames[it.userId] ?: it.name) }
        .filter { person ->
            wanted.isEmpty() ||
                person.name.contains(wanted, ignoreCase = true) ||
                person.member.name.contains(wanted, ignoreCase = true) ||
                person.member.userId.contains(wanted, ignoreCase = true)
        }
    return buildList(found.size) {
        found.groupBy { roleName(it.member.powerLevel) }.forEach { (title, people) ->
            add(MemberRow.Group(title, people.size))
            addAll(people.sortedByDescending { isOnline(presence[it.member.userId]) })
        }
    }
}

private const val ADMIN_LEVEL = 100L
private const val MODERATOR_LEVEL = 50L

fun roleName(level: Long, roles: Roles?): String {
    val custom = roles?.custom?.firstOrNull { it.level == level }
    return when {
        custom != null -> custom.name
        level >= ADMIN_LEVEL -> "Admin"
        level == MODERATOR_LEVEL -> "Moderator"
        level == 0L -> "Member"
        else -> "Level $level"
    }
}

fun isOnline(info: PresenceInfo?) = info != null && info.presence != Presence.OFFLINE
