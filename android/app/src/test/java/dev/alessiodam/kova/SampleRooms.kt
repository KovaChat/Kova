package dev.alessiodam.kova

import dev.alessiodam.kova.core.Channel
import dev.alessiodam.kova.core.ChannelKind
import dev.alessiodam.kova.core.RoomPlace
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.RoomSummary

fun sampleRoom(id: String, direct: Boolean = false, unread: Int = 0) = RoomSummary(
    id = id,
    name = id,
    isDirect = direct,
    isSpace = false,
    isVoice = false,
    encrypted = false,
    newcomersReadHistory = false,
    unreadMessages = unread.toUInt(),
    unreadMentions = 0u,
    unreadIsEstimate = false,
    invited = false,
    invitedBy = null,
    knocked = false,
    markedUnread = false,
    place = RoomPlace.NORMAL,
    replacedBy = null,
    replaces = null,
    serverNotices = false,
    avatar = null,
    callMembers = emptyList(),
    directUser = if (direct) "@$id:localhost" else null,
    topic = "",
    address = null,
    joinedMembers = 2uL,
    parentSpace = null,
    rights = null,
)

fun sampleRights(all: Boolean) = RoomRights(
    sendMessages = all,
    sendStickers = all,
    sendPolls = all,
    vote = all,
    endPolls = all,
    react = all,
    redactOwn = all,
    redactOthers = all,
    pin = all,
    mentionRoom = all,
    call = all,
    invite = all,
    kick = all,
    ban = all,
    unban = all,
    setName = all,
    setTopic = all,
    setAvatar = all,
    setEncryption = all,
    setAccess = all,
    setGuests = all,
    setHistory = all,
    setAddresses = all,
    setServerAccess = all,
    setPolicyServer = all,
    setPowerLevels = all,
    setCustomRoles = all,
    upgrade = all,
    manageRooms = all,
    editEmoji = all,
    editSounds = all,
)

fun sampleChannel(
    id: String,
    kind: ChannelKind = ChannelKind.ROOM,
    depth: Int = 0,
    voice: Boolean = false,
) = Channel(id, id, kind, voice, "space", depth.toUByte())
