package dev.alessiodam.kova

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.chat.DateSearch
import dev.alessiodam.kova.chat.MenuRights
import dev.alessiodam.kova.chat.MessageAction
import dev.alessiodam.kova.chat.MessageMenu
import dev.alessiodam.kova.chat.canWrite
import dev.alessiodam.kova.chat.plainOf
import dev.alessiodam.kova.chat.readersOf
import dev.alessiodam.kova.core.Image
import dev.alessiodam.kova.core.MediaPreviewCommand
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.core.Mention
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.Moderation
import dev.alessiodam.kova.core.PresenceInfo
import dev.alessiodam.kova.core.ReportTarget
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.SecurityCommand
import dev.alessiodam.kova.media.Caption
import dev.alessiodam.kova.media.Shown
import dev.alessiodam.kova.media.Slide
import dev.alessiodam.kova.members.ProfileRow
import dev.alessiodam.kova.members.ProfileSheet
import dev.alessiodam.kova.packs.customEmoji
import dev.alessiodam.kova.picker.PickerTarget
import dev.alessiodam.kova.picker.gifIn
import dev.alessiodam.kova.rooms.notifyIcon
import dev.alessiodam.kova.settings.Section
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Ask
import dev.alessiodam.kova.state.ChatModel
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.state.Side
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.state.openSearch
import dev.alessiodam.kova.state.openWhenJoined
import dev.alessiodam.kova.state.quote
import dev.alessiodam.kova.state.react
import dev.alessiodam.kova.state.showSource
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Sheet

@Composable
fun MenuOf(state: AppState, chat: ChatModel, menu: Overlay.Menu, onClosed: () -> Unit) {
    val row = menu.row
    val id = row.message.id
    val gif = gifIn(row.message, row.message.links.firstNotNullOfOrNull { state.previews.get(it)?.gif })
    MessageMenu(
        row,
        MenuRights(
            chat.room.rights,
            canWrite(chat.room, menu.conversation),
            id.value in chat.pins,
            menu.conversation.rootId != null,
            gif?.let { state.gifs.isFavorite(it.url) },
        ),
        state.emoji.settings.quickReactions,
        { state.react(id, it) },
        { state.overlay = Overlay.Picker(PickerTarget({ state.react(id, it) })) },
        { action ->
            when (action) {
                MessageAction.Reply -> menu.conversation.composer.reply(id)
                MessageAction.Edit -> edit(state, menu)
                MessageAction.ShowMedia ->
                    state.client.mediaPreviews(MediaPreviewCommand.Show(id, true))
                MessageAction.HideMedia ->
                    state.client.mediaPreviews(MediaPreviewCommand.Show(id, false))
                MessageAction.OpenThread, MessageAction.CreateThread -> chat.openThread(id.value)
                MessageAction.CopyText -> state.copy(plainOf(row.message))
                MessageAction.SelectText ->
                    state.overlay = Overlay.SelectText(plainOf(row.message))
                MessageAction.Pin -> state.client.pin(id, true)
                MessageAction.Unpin -> state.client.pin(id, false)
                MessageAction.CopyLink ->
                    state.client.room(RoomCommand.MakeLink(chat.room.id, id.value))
                MessageAction.Delete -> state.overlay = Overlay.Reason(Ask.Delete(id))
                MessageAction.Report -> state.overlay = Overlay.Reason(
                    Ask.Report(ReportTarget.Message(chat.room.id, id.value), "this message"),
                )
                MessageAction.Forward -> state.overlay = Overlay.Forward(id)
                MessageAction.Source -> state.showSource(id)
                MessageAction.Quote -> state.quote(row, menu.conversation)
                MessageAction.Favorite, MessageAction.Unfavorite ->
                    gif?.let(state.gifs::toggleFavorite)
                MessageAction.CopyEmoji ->
                    state.overlay = Overlay.CopyEmoji(customEmoji(row.message))
                MessageAction.Readers -> state.overlay =
                    Overlay.Readers(readersOf(menu.conversation.rows, id.value))
            }
        },
        onClosed,
    )
}

private fun edit(state: AppState, menu: Overlay.Menu) {
    val message = menu.row.message
    val composer = menu.conversation.composer
    val poll = (message.body as? MessageBody.Poll)?.value
    if (poll == null) {
        composer.edit(message.id, plainOf(message))
    } else {
        state.overlay = Overlay.NewPoll(composer, edited = message.id to poll)
    }
}

@Composable
fun ProfileOf(state: AppState, shown: Overlay.Profile, onClosed: () -> Unit) {
    val people = state.people
    ProfileSheet(
        shown.userId,
        shown.name,
        people.nicknames[shown.userId],
        shown.avatar,
        people.card?.takeIf { it.userId == shown.userId },
        people.presence[shown.userId]
            ?: people.own?.takeIf { it.userId == shown.userId }?.let { PresenceInfo(it.presence, null, it.status) },
        state.rooms.view.space != null,
        state.clock::time,
        profileRows(state, shown),
        { state.copy(shown.userId) },
        state::openWhenJoined,
        onClosed,
        onEdit = { state.page = Page.Settings(Section.Profile) }.takeIf { shown.userId == people.userId },
        onPicture = { media ->
            val image = Image(media, shown.name, null, null, null, false, null, null, false)
            val caption = Caption(people.name(shown.userId, shown.name))
            state.overlay = Overlay.Viewer(listOf(Shown(Slide.Picture(media.key, image), caption = caption)), 0)
        },
    )
}

private fun profileRows(state: AppState, shown: Overlay.Profile): List<ProfileRow> = buildList {
    val userId = shown.userId
    val name = state.people.name(userId, shown.name)
    val own = userId == state.people.userId
    val chat = state.chat
    if (own) {
        add(ProfileRow(Icons.Edit, "Set a status", steps = true) {
            state.overlay = Overlay.Status
        })
        add(ProfileRow(Icons.Members, "Switch account", steps = true) {
            state.overlay = Overlay.Accounts
        })
    }
    chat?.takeIf { canWrite(it.room, it.main) }?.let { open ->
        add(ProfileRow(Icons.Mention, "Mention") {
            val thread = (open.side as? Side.Thread)?.conversation
            if (thread == null) {
                open.show(null)
            }
            (thread ?: open.main).composer.mention(Mention.User(userId, shown.name))
        })
    }
    if (!own) {
        add(ProfileRow(Icons.Message, "Message") {
            state.client.changeMembership(MembershipChange.StartDirect(userId))
        })
    }
    if (own) {
        return@buildList
    }
    val nicknamed = userId in state.people.nicknames
    add(ProfileRow(Icons.AccountEdit, if (nicknamed) "Change nickname" else "Set nickname", steps = true) {
        state.overlay = Overlay.Nickname(userId, shown.name)
    })
    val ignored = userId in state.people.ignored
    add(
        ProfileRow(
            if (ignored) Icons.Eye else Icons.EyeOff,
            if (ignored) "Stop ignoring" else "Ignore",
        ) { state.client.setIgnored(userId, !ignored) },
    )
    add(ProfileRow(Icons.ShieldLock, "Verify") {
        state.client.security(SecurityCommand.VerifyUser(userId))
    })
    val member = chat?.members?.find(userId)
    val moderate = { moderation: Moderation ->
        chat?.let {
            val ask = Ask.Moderate(it.room.id, userId, name, moderation)
            state.overlay = Overlay.Reason(ask)
        }
        Unit
    }
    val rights = chat?.room?.rights
    if (member?.canKick == true && rights.allows(RoomRights::kick)) {
        add(ProfileRow(Icons.AccountRemove, "Remove from the room", true, steps = true) {
            moderate(Moderation.KICK)
        })
    }
    if (member?.canBan == true && rights.allows(RoomRights::ban)) {
        add(ProfileRow(Icons.Ban, "Ban", true, steps = true) { moderate(Moderation.BAN) })
    }
    add(ProfileRow(Icons.Flag, "Report", true, steps = true) {
        state.overlay = Overlay.Reason(Ask.Report(ReportTarget.User(userId), name))
    })
}

@Composable
fun ChatMenu(state: AppState, chat: ChatModel, onClosed: () -> Unit) {
    Sheet(onClosed, title = chat.room.name) { sheet ->
        MenuRow(Icons.Search, "Search", { sheet.close { state.openSearch(chat) } })
        MenuRow(Icons.Thread, "Threads", { sheet.close { chat.show(Side.Threads) } })
        MenuRow(Icons.Pin, "Pinned messages", { sheet.close { chat.show(Side.Pins) } })
        val room = chat.room
        MenuRow(notifyIcon(state.rules?.rooms?.get(room.id)), "Notifications", {
            sheet.step { state.overlay = Overlay.Notify(room.id, room.name, false) }
        }, opens = true)
        MenuRow(Icons.Image, "Pictures and videos", {
            sheet.step { state.overlay = Overlay.Previews(room.id) }
        }, opens = true)
        if (state.features.jumpToDate) {
            MenuRow(Icons.Calendar, "Jump to a date", {
                sheet.close { state.overlay = Overlay.JumpToDate(DateSearch(room.id)) }
            })
        }
        if (!room.isDirect && room.rights.allows(RoomRights::invite)) {
            MenuRow(Icons.AccountPlus, "Invite people", {
                sheet.close { state.page = Page.Invite(room.id) }
            })
        }
        MenuRow(Icons.Settings, "Room settings", {
            sheet.close { state.page = Page.RoomSettings(room.id) }
        })
    }
}
