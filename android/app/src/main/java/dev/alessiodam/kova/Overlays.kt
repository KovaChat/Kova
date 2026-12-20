package dev.alessiodam.kova

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.calls.JoinSheet
import dev.alessiodam.kova.calls.SoundSheet
import dev.alessiodam.kova.chat.DatePrompt
import dev.alessiodam.kova.chat.EditsSheet
import dev.alessiodam.kova.chat.NicknameForm
import dev.alessiodam.kova.chat.PeekSheet
import dev.alessiodam.kova.chat.ReactionsSheet
import dev.alessiodam.kova.chat.ReadersSheet
import dev.alessiodam.kova.chat.ReasonForm
import dev.alessiodam.kova.chat.RoomPickerSheet
import dev.alessiodam.kova.chat.SelectTextSheet
import dev.alessiodam.kova.chat.SourceSheet
import dev.alessiodam.kova.compose.AddSheet
import dev.alessiodam.kova.compose.LocationForm
import dev.alessiodam.kova.compose.PersonalSheet
import dev.alessiodam.kova.compose.PollForm
import dev.alessiodam.kova.core.PollCommand
import dev.alessiodam.kova.core.QrLoginCommand
import dev.alessiodam.kova.media.SlideViewer
import dev.alessiodam.kova.packs.CopyEmojiSheet
import dev.alessiodam.kova.picker.PickerSheet
import dev.alessiodam.kova.rooms.AddMenu
import dev.alessiodam.kova.rooms.CategoryMenu
import dev.alessiodam.kova.rooms.LeavePrompt
import dev.alessiodam.kova.rooms.MoveSheet
import dev.alessiodam.kova.rooms.NotifySheet
import dev.alessiodam.kova.rooms.PreviewsSheet
import dev.alessiodam.kova.rooms.RoomCard
import dev.alessiodam.kova.rooms.RoomMenu
import dev.alessiodam.kova.rooms.SpaceMenu
import dev.alessiodam.kova.security.QrScanPrompt
import dev.alessiodam.kova.security.UnverifiedPrompt
import dev.alessiodam.kova.settings.AccountsSheet
import dev.alessiodam.kova.settings.FormPrompt
import dev.alessiodam.kova.settings.StatusForm
import dev.alessiodam.kova.spaces.CreateForm
import dev.alessiodam.kova.spaces.DeletePrompt
import dev.alessiodam.kova.spaces.LeaveSpacePrompt
import dev.alessiodam.kova.spaces.SpaceProfileForm
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.forward
import dev.alessiodam.kova.transfers.TransferMenu
import dev.alessiodam.kova.ui.Prompt

@Composable
fun Overlays(state: AppState) {
    val overlay = state.overlay ?: return
    val close = {
        if (state.overlay === overlay) {
            state.overlay = null
        }
    }
    when (overlay) {
        is Overlay.Menu -> state.chat?.let { MenuOf(state, it, overlay, close) }
        is Overlay.SelectText -> SelectTextSheet(overlay.text, close)
        is Overlay.Reason -> ReasonForm(overlay.ask, state.client, close)
        is Overlay.Add -> AddSheet(
            overlay.pickers,
            overlay.direct,
            { state.overlay = Overlay.NewPoll(overlay.composer, back = overlay) }
                .takeIf { overlay.polls },
            { state.overlay = Overlay.Location(overlay.composer, overlay) },
            close,
        )
        is Overlay.NewPoll -> PollForm(
            overlay.question,
            overlay.edited,
            overlay.composer::poll,
            close,
            overlay.back?.let { { state.overlay = it } },
        )
        is Overlay.Location ->
            LocationForm(overlay.composer::share, close) { state.overlay = overlay.back }
        is Overlay.Personal -> PersonalSheet(state, overlay.question, close)
        is Overlay.Picker -> PickerSheet(
            state.emoji,
            state.gifs,
            overlay.target,
            { state.overlay = Overlay.CopyEmoji(listOf(it)) },
            close,
        )
        is Overlay.ChatMenu -> ChatMenu(state, overlay.chat, close)
        is Overlay.Reactions -> ReactionsSheet(
            overlay.message,
            state.people,
            state.chat?.members,
            { userId, name -> state.openProfile(userId, name, null) },
            close,
        )
        is Overlay.Readers -> ReadersSheet(
            overlay.users,
            state.people,
            state.chat?.members,
            { userId, name -> state.openProfile(userId, name, null) },
            close,
        )
        is Overlay.CopyEmoji -> CopyEmojiSheet(state, overlay.sources, close)
        is Overlay.Peek -> PeekSheet(state, overlay.name, overlay.model, close)
        is Overlay.Edits -> EditsSheet(state.edits, state.clock, close)
        is Overlay.Source -> SourceSheet(state.source, state.copy, close)
        is Overlay.Forward -> RoomPickerSheet(
            state,
            "Forward",
            { state.forward(overlay.id, it) },
            close,
        )
        is Overlay.Confirm -> Prompt(
            overlay.title,
            overlay.accept,
            {
                close()
                overlay.onAccept()
            },
            close,
            hint = overlay.hint,
            danger = overlay.danger,
        )
        is Overlay.Room -> RoomMenu(state, overlay.row, close)
        is Overlay.Space -> SpaceMenu(state, overlay.id, close)
        is Overlay.Category -> CategoryMenu(state, overlay.row, close)
        Overlay.AddMenu -> AddMenu(state, close)
        is Overlay.JumpToDate -> DatePrompt(state, overlay.search, close)
        is Overlay.Previews -> PreviewsSheet(state, overlay, close)
        is Overlay.Notify -> NotifySheet(state, overlay, close)
        is Overlay.MoveTo -> MoveSheet(state, overlay, close)
        is Overlay.Create -> CreateForm(state, overlay.target, state.client::server, close)
        is Overlay.Delete -> DeletePrompt(state, overlay, close)
        is Overlay.LeaveSpace -> LeaveSpacePrompt(state, overlay, close)
        is Overlay.SpaceProfile -> SpaceProfileForm(state, overlay, close)
        Overlay.Status -> StatusForm(state, close)
        Overlay.Accounts -> AccountsSheet(state, close)
        is Overlay.Asked -> FormPrompt(overlay.form, close)
        Overlay.ScanToLink -> QrScanPrompt(
            "Choose to log in with a QR code on the new device, then scan the code it shows.",
            { state.client.qrLogin(QrLoginCommand.Scan(it)) },
            close,
        )
        Overlay.ScanToLogIn -> QrScanPrompt(
            "On a device where you are logged in, open its settings and choose to link a new device.",
            state.client::loginByScanning,
            close,
        )
        Overlay.Unverified -> UnverifiedPrompt(state, close)
        is Overlay.Leave -> LeavePrompt(state, overlay, close)
        is Overlay.RoomCard -> RoomCard(state, overlay.address, close)
        is Overlay.Sound -> SoundSheet(state, overlay.userId, overlay.name, close)
        is Overlay.JoinCall -> JoinSheet(state, overlay.roomId, close)
        is Overlay.Transfer -> TransferMenu(state, overlay, close)
        is Overlay.Viewer -> SlideViewer(state.gifs, state.files, overlay.slides, overlay.at, close)
        is Overlay.Profile -> ProfileOf(state, overlay, close)
        is Overlay.Nickname -> NicknameForm(
            overlay.name,
            state.people.nicknames[overlay.userId],
            { state.client.setNickname(overlay.userId, it) },
            close,
        )
        is Overlay.EndPoll -> Prompt(
            "End this poll?",
            "End poll",
            {
                overlay.conversation.composer.poll(PollCommand.End(overlay.id))
                close()
            },
            close,
            hint = "Nobody can vote anymore, and everyone sees the results.",
        )
    }
}
