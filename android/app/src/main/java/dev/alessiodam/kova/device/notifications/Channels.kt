package dev.alessiodam.kova.device.notifications

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.ContentResolver
import android.content.Context
import android.media.AudioAttributes
import android.net.Uri
import androidx.annotation.RawRes
import dev.alessiodam.kova.R

const val MESSAGES = "messages-kova"
const val INVITES = "invites"
const val INCOMING_CALLS = "incoming-calls-kova"
const val CALLS_IN_APP = "calls-in-app-kova"
const val RUNNING_CALL = "running-call"
const val TRANSFERS = "transfers"
private val PreviousChannels = listOf("messages", "incoming-calls", "calls-in-app")
private val RingPattern = longArrayOf(0, 800, 1200)

fun createChannels(context: Context) {
    val messages = NotificationChannel(
        MESSAGES,
        "Messages",
        NotificationManager.IMPORTANCE_HIGH,
    ).apply { setSound(sound(context, R.raw.message), attributes(AudioAttributes.USAGE_NOTIFICATION)) }
    val invites = NotificationChannel(
        INVITES,
        "Invites",
        NotificationManager.IMPORTANCE_HIGH,
    ).apply { setSound(sound(context, R.raw.invite), attributes(AudioAttributes.USAGE_NOTIFICATION)) }
    val ringtone = sound(context, R.raw.ringtone)
    val incoming = ringing(INCOMING_CALLS, "Incoming calls", NotificationManager.IMPORTANCE_HIGH, ringtone)
    val inApp = ringing(
        CALLS_IN_APP,
        "Incoming calls while Kova is open",
        NotificationManager.IMPORTANCE_DEFAULT,
        ringtone,
    )
    val running = NotificationChannel(
        RUNNING_CALL,
        "Running call",
        NotificationManager.IMPORTANCE_LOW,
    )
    val transfers = NotificationChannel(
        TRANSFERS,
        "File transfers",
        NotificationManager.IMPORTANCE_LOW,
    )
    val manager = context.getSystemService(NotificationManager::class.java)
    PreviousChannels.forEach(manager::deleteNotificationChannel)
    manager.createNotificationChannels(listOf(messages, invites, incoming, inApp, running, transfers))
}

private fun sound(context: Context, @RawRes id: Int): Uri = Uri.Builder()
    .scheme(ContentResolver.SCHEME_ANDROID_RESOURCE)
    .authority(context.packageName)
    .appendPath(context.resources.getResourceTypeName(id))
    .appendPath(context.resources.getResourceEntryName(id))
    .build()

private fun ringing(id: String, name: String, importance: Int, ringtone: Uri) =
    NotificationChannel(id, name, importance).apply {
        setSound(ringtone, attributes(AudioAttributes.USAGE_NOTIFICATION_RINGTONE))
        vibrationPattern = RingPattern
    }

private fun attributes(usage: Int): AudioAttributes = AudioAttributes.Builder()
    .setUsage(usage)
    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
    .build()
