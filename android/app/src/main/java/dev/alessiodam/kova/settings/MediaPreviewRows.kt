package dev.alessiodam.kova.settings

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.core.MediaPreviewCommand
import dev.alessiodam.kova.core.MediaPreviews
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.SwitchRow

@Composable
fun MediaPreviewRows(state: AppState) {
    val now = state.mediaPreviews
    ListRow(
        "Show pictures and videos",
        detail = "Hidden ones are only loaded when you choose to see them.",
    )
    MediaPreviews.entries.forEach { choice ->
        val label = when (choice) {
            MediaPreviews.EVERYWHERE -> "In all rooms"
            MediaPreviews.PRIVATE_ROOMS -> "Only in private rooms"
            MediaPreviews.NEVER -> "Never"
        }
        RadioRow(
            label,
            now.media == choice,
            { state.client.mediaPreviews(MediaPreviewCommand.SetMedia(choice)) },
        )
    }
    SwitchRow(
        "Show pictures of invites",
        now.invitePictures,
        { state.client.mediaPreviews(MediaPreviewCommand.SetInvitePictures(it)) },
        detail = "The picture of the room or of the person who invites you.",
    )
}
