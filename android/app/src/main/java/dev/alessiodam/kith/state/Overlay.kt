package dev.alessiodam.kith.state

import dev.alessiodam.kith.chat.ChatRow
import dev.alessiodam.kith.chat.DateSearch
import dev.alessiodam.kith.chat.PeekModel
import dev.alessiodam.kith.compose.ComposerModel
import dev.alessiodam.kith.compose.PersonalQuestion
import dev.alessiodam.kith.compose.Pickers
import dev.alessiodam.kith.core.MediaRef
import dev.alessiodam.kith.core.Message
import dev.alessiodam.kith.core.MessageId
import dev.alessiodam.kith.core.Moderation
import dev.alessiodam.kith.core.Poll
import dev.alessiodam.kith.core.ReportTarget
import dev.alessiodam.kith.media.Shown
import dev.alessiodam.kith.packs.CopySource
import dev.alessiodam.kith.picker.PickerTarget
import dev.alessiodam.kith.rooms.RoomRow
import dev.alessiodam.kith.rooms.SidebarRow
import dev.alessiodam.kith.settings.Form
import dev.alessiodam.kith.settings.Section
import dev.alessiodam.kith.spaces.CreateTarget

sealed interface Overlay {
    class Menu(val row: ChatRow.Text, val conversation: Conversation) : Overlay
    class SelectText(val text: String) : Overlay
    class EndPoll(val id: MessageId, val conversation: Conversation) : Overlay
    class Reason(val ask: Ask) : Overlay
    class Add(
        val pickers: Pickers,
        val direct: (() -> Unit)?,
        val composer: ComposerModel,
        val polls: Boolean,
    ) : Overlay

    class NewPoll(
        val composer: ComposerModel,
        val question: String = "",
        val edited: Pair<MessageId, Poll>? = null,
        val back: Overlay? = null,
    ) : Overlay

    class Location(val composer: ComposerModel, val back: Overlay) : Overlay
    class Personal(val question: PersonalQuestion) : Overlay
    class Picker(val target: PickerTarget) : Overlay
    class Leave(val id: String, val name: String, val direct: Boolean) : Overlay
    class RoomCard(val address: String) : Overlay
    class ChatMenu(val chat: ChatModel) : Overlay
    class Reactions(val message: Message) : Overlay
    class Readers(val users: List<String>) : Overlay
    class CopyEmoji(val sources: List<CopySource>) : Overlay
    class Peek(val name: String, val model: PeekModel) : Overlay
    class Edits(val id: MessageId) : Overlay
    class Source(val id: MessageId) : Overlay
    class Forward(val id: MessageId) : Overlay
    class Confirm(
        val title: String,
        val accept: String,
        val hint: String,
        val danger: Boolean = false,
        val onAccept: () -> Unit,
    ) : Overlay

    class Room(val row: RoomRow) : Overlay
    class Space(val id: String) : Overlay
    class Category(val row: SidebarRow.Category) : Overlay
    data object AddMenu : Overlay
    class Previews(val id: String) : Overlay
    class JumpToDate(val search: DateSearch) : Overlay
    class Notify(val id: String, val name: String, val space: Boolean) : Overlay
    class MoveTo(val spaceId: String, val id: String) : Overlay
    class Create(val target: CreateTarget?) : Overlay
    class Delete(
        val spaceId: String,
        val id: String,
        val name: String,
        val category: Boolean,
    ) : Overlay

    class SpaceProfile(val id: String, val name: String) : Overlay
    class LeaveSpace(val id: String, val name: String) : Overlay
    data object Status : Overlay
    data object Accounts : Overlay
    data object ScanToLink : Overlay
    data object ScanToLogIn : Overlay
    data object Unverified : Overlay
    class Asked(val form: Form) : Overlay
    class JoinCall(val roomId: String) : Overlay
    class Transfer(val id: String, val name: String) : Overlay
    class Sound(val userId: String, val name: String) : Overlay
    class Viewer(val slides: List<Shown>, val at: Int) : Overlay
    class Nickname(val userId: String, val name: String) : Overlay
    class Profile(val userId: String, val name: String, val avatar: MediaRef?) : Overlay
}

sealed interface Ask {
    class Moderate(
        val roomId: String,
        val userId: String,
        val name: String,
        val moderation: Moderation,
    ) : Ask

    class Delete(val id: MessageId) : Ask

    class Report(val target: ReportTarget, val name: String) : Ask
}

sealed interface Page {
    data object Find : Page
    data object Explore : Page
    data object Inbox : Page
    data object Invites : Page
    data class Settings(val section: Section? = null) : Page
    data class RoomSettings(val id: String, val back: Page? = null) : Page
    data class Invite(val id: String, val back: Page? = null) : Page
}
