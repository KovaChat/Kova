package dev.alessiodam.kova.device.push

import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import dev.alessiodam.kova.device.kova
import kotlinx.coroutines.runBlocking

class PushService : FirebaseMessagingService() {
    override fun onMessageReceived(message: RemoteMessage) {
        val roomId = message.data["room_id"] ?: return
        val eventId = message.data["event_id"] ?: return
        runBlocking { kova.pushed(roomId, eventId) }
    }

    override fun onNewToken(token: String) = kova.pushRenewed(token)
}
