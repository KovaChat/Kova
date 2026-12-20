package dev.alessiodam.kova.chat

import dev.alessiodam.kova.core.Notice
import dev.alessiodam.kova.core.StateChange
import dev.alessiodam.kova.core.Verb
import dev.alessiodam.kova.core.noticeSentence
import dev.alessiodam.kova.core.noticeVerb
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons

class NoticeWords(
    val sentence: (Notice) -> String = ::noticeSentence,
    val verb: (StateChange) -> Verb? = ::noticeVerb,
)

fun named(notice: Notice, nicknames: Map<String, String>): Notice = if (nicknames.isEmpty()) {
    notice
} else {
    val change = notice.change
    notice.copy(
        senderName = nicknames[notice.senderId] ?: notice.senderName,
        subjectName = nicknames[notice.subjectId] ?: notice.subjectName,
        change = if (change is StateChange.Roles) {
            change.copy(
                change.value.map { it.copy(userId = nicknames[it.userId] ?: it.userId) },
            )
        } else {
            change
        },
    )
}

fun noticeIcon(change: StateChange): Icon = when (change) {
    StateChange.Joined -> Icons.LogIn
    StateChange.Left -> Icons.LogOut
    StateChange.Invited, StateChange.AskedToJoin -> Icons.AccountPlus
    StateChange.Kicked, StateChange.StoppedAsking, StateChange.RequestDeclined ->
        Icons.AccountRemove
    StateChange.Banned, StateChange.Unbanned -> Icons.Ban
    is StateChange.Renamed, StateChange.AvatarChanged -> Icons.AccountEdit
    is StateChange.RoomName, is StateChange.Topic -> Icons.Edit
    StateChange.RoomAvatar -> Icons.Image
    StateChange.Encrypted -> Icons.Lock
    StateChange.Pinned, StateChange.PinsChanged -> Icons.Pin
    StateChange.Unpinned -> Icons.PinOff
    else -> Icons.Settings
}

fun summary(members: List<Pair<String, Verb>>): String = members.distinct()
    .groupBy({ it.second }, { it.first })
    .entries
    .joinToString { (verb, names) ->
        when (names.size) {
            1 -> "${names[0]} ${verb.one}"
            2 -> "${names[0]} and 1 other ${verb.many}"
            else -> "${names[0]} and ${names.size - 1} others ${verb.many}"
        }
    }
