package dev.alessiodam.kova.state

import android.os.Build
import dev.alessiodam.kova.chat.dateFound
import dev.alessiodam.kova.core.PreviewAnswer
import dev.alessiodam.kova.core.RoomEvent
import dev.alessiodam.kova.spaces.Advanced

fun AppState.roomEvent(event: RoomEvent) {
    manage?.handle(event)
    when (event) {
        is RoomEvent.DateFound -> dateFound(event.roomId, event.found)
        is RoomEvent.Failed -> failed(event.value)
        is RoomEvent.Preview -> {
            if ((overlay as? Overlay.RoomCard)?.address == event.address) {
                card = event.preview
            }
            (event.preview as? PreviewAnswer.Loaded)?.let { rooms.previewed(event.address, it.value) }
        }
        is RoomEvent.Versions -> if (overlay is Overlay.Create) {
            advanced = Advanced(event)
        }
        is RoomEvent.Peeked -> (overlay as? Overlay.Peek)?.model
            ?.takeIf { it.roomId == event.roomId }
            ?.handle(event.page)
        is RoomEvent.Link -> {
            copy(event.value)
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                toasts.info("Link copied.")
            }
        }
        is RoomEvent.Upgraded -> {
            page = null
            openWhenJoined(event.replacement)
        }
        RoomEvent.Reported ->
            toasts.info("Thanks. The admins of your homeserver got your report.")
        else -> Unit
    }
}
