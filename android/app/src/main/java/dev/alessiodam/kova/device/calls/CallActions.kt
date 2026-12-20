package dev.alessiodam.kova.device.calls

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import dev.alessiodam.kova.device.kova

enum class CallAction { HANG_UP, DECLINE, MUTE, UNMUTE }

class CallActions : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val action = CallAction.entries.firstOrNull { it.name == intent.action } ?: return
        val kova = context.kova
        when (action) {
            CallAction.HANG_UP -> kova.withClient { it.leaveCall() }
            CallAction.DECLINE -> kova.withClient { it.declineCall() }
            CallAction.MUTE -> kova.mute(true)
            CallAction.UNMUTE -> kova.mute(false)
        }
    }
}

fun pending(context: Context, action: CallAction): PendingIntent {
    val intent = Intent(context, CallActions::class.java).setAction(action.name)
    return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
}
