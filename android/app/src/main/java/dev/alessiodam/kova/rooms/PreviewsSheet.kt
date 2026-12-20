package dev.alessiodam.kova.rooms

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.core.MediaPreviewCommand
import dev.alessiodam.kova.core.RoomMediaPreviews
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Sheet

@Composable
fun PreviewsSheet(state: AppState, shown: Overlay.Previews, onClosed: () -> Unit) {
    val current = state.mediaPreviews.rooms[shown.id] ?: RoomMediaPreviews.LIKE_OTHERS
    Sheet(onClosed, title = "Pictures and videos") { sheet ->
        RoomMediaPreviews.entries.forEach { choice ->
            val (icon, label) = when (choice) {
                RoomMediaPreviews.LIKE_OTHERS -> Icons.Image to "Like my other rooms"
                RoomMediaPreviews.SHOW -> Icons.Eye to "Show"
                RoomMediaPreviews.HIDE -> Icons.EyeOff to "Don't show"
            }
            ListRow(
                label,
                onClick = {
                    sheet.close {
                        state.client.mediaPreviews(MediaPreviewCommand.SetRoom(shown.id, choice))
                    }
                },
                leading = { Glyph(icon) },
            ) {
                if (choice == current) Glyph(Icons.Check, label = "On")
            }
        }
    }
}
