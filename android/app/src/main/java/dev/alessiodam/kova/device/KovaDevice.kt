package dev.alessiodam.kova.device

import android.content.Context
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.IncomingCall
import dev.alessiodam.kova.state.Avatars
import dev.alessiodam.kova.state.Preferences
import dev.alessiodam.kova.theme.Type
import kotlinx.coroutines.flow.StateFlow

interface KovaDevice {
    val type: Type
    val avatars: Avatars?
    val preferences: Preferences
    val incomingCall: StateFlow<IncomingCall?>

    fun withClient(act: (ClientInterface) -> Unit)

    fun mute(on: Boolean)

    fun startScreen()

    suspend fun pushed(roomId: String, eventId: String)

    fun pushRenewed(token: String)
}

val Context.kova get() = applicationContext as KovaDevice
