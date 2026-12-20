package dev.alessiodam.kova.device

import android.content.Context
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Event
import dev.alessiodam.kova.core.IncomingCall
import dev.alessiodam.kova.device.calls.CallDevice
import dev.alessiodam.kova.device.calls.Ringing
import dev.alessiodam.kova.device.media.forgetShared
import dev.alessiodam.kova.device.notifications.MessageNotifications
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

private const val UNKNOWN_ROOM = "Call"

class DeviceEvents(context: Context, client: ClientInterface, scope: CoroutineScope) {
    val ringing = Ringing(context)
    private val incoming = MutableStateFlow<IncomingCall?>(null)
    val incomingCall = incoming.asStateFlow()
    val messages = MessageNotifications(context)
    val calls = CallDevice(context, client, scope)

    init {
        scope.launch { forgetShared(context) }
    }

    fun handle(
        event: Event,
        roomName: (id: String) -> String?,
        personName: (id: String, given: String) -> String,
        roundAvatars: Boolean,
        mayAnswer: (roomId: String) -> Boolean,
    ) {
        when (event) {
            is Event.Call -> {
                val title = event.value?.let { roomName(it.roomId) } ?: UNKNOWN_ROOM
                calls.update(event.value, title)
            }
            is Event.IncomingCall -> {
                val call = event.value?.let { it.copy(name = personName(it.userId, it.name)) }
                incoming.value = call
                ringing.update(call)
            }
            is Event.Notification -> messages.post(
                event,
                personName(event.senderId, event.senderName),
                roundAvatars,
                mayAnswer(event.roomId),
            )
            is Event.LoggedOut, is Event.SessionEnded -> messages.clearAll()
            else -> Unit
        }
    }
}
