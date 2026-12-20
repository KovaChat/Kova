package dev.alessiodam.kova.device.calls

import android.Manifest.permission.POST_NOTIFICATIONS
import android.annotation.SuppressLint
import android.app.Notification
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.Person
import dev.alessiodam.kova.R
import dev.alessiodam.kova.core.IncomingCall
import dev.alessiodam.kova.device.notifications.CALLS_IN_APP
import dev.alessiodam.kova.device.notifications.INCOMING_CALLS

private const val RINGING = 3
private const val LONGEST_RING_MS = 60_000L

fun callLabel(call: IncomingCall) = if (call.video) "Incoming video call" else "Incoming call"

@SuppressLint("MissingPermission")
class Ringing(private val context: Context) {
    private val manager = NotificationManagerCompat.from(context)

    private var shown: IncomingCall? = null
    private var inApp = false

    fun appShown(visible: Boolean) {
        if (visible != inApp) {
            inApp = visible
            shown?.let {
                manager.cancel(RINGING)
                update(it)
            }
        }
    }

    fun update(call: IncomingCall?) {
        shown = call
        if (call == null || call.silent) {
            manager.cancel(RINGING)
            return
        }
        val allowed = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            context.checkSelfPermission(POST_NOTIFICATIONS) == PERMISSION_GRANTED
        if (allowed) manager.notify(RINGING, notification(call))
    }

    private fun notification(call: IncomingCall): Notification {
        val person = Person.Builder().setName(call.name).setImportant(true).build()
        val decline = pending(context, CallAction.DECLINE)
        val answer = screen(IncomingCallActivity.ANSWER)
        val style = NotificationCompat.CallStyle.forIncomingCall(person, decline, answer)
            .setIsVideo(call.video)
        return NotificationCompat.Builder(context, if (inApp) CALLS_IN_APP else INCOMING_CALLS)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(call.name)
            .setContentText(callLabel(call))
            .setStyle(style)
            .setContentIntent(screen(null))
            .setFullScreenIntent(screen(null), true)
            .setCategory(NotificationCompat.CATEGORY_CALL)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setOngoing(true)
            .setTimeoutAfter(LONGEST_RING_MS)
            .build()
            .apply { flags = flags or Notification.FLAG_INSISTENT }
    }

    private fun screen(action: String?): PendingIntent {
        val intent = Intent(context, IncomingCallActivity::class.java)
            .setAction(action)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
    }
}
