package dev.alessiodam.kova.device.notifications

import android.Manifest.permission.POST_NOTIFICATIONS
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.Rect
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationCompat.MessagingStyle
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.Person
import androidx.core.app.RemoteInput
import androidx.core.graphics.createBitmap
import androidx.core.graphics.drawable.IconCompat
import dev.alessiodam.kova.R
import dev.alessiodam.kova.core.Event

private const val MESSAGE = 1
private const val OFFER = 4
private const val INVITE = 5
private const val AVATAR_SIDE = 128
private const val SQUARE_CORNER = 1f / 12
private const val UNKNOWN = "unknown"

class OfferNotice(val id: String, val roomId: String, val sender: String, val text: String)

@SuppressLint("MissingPermission")
class MessageNotifications(private val context: Context) {
    private val manager = NotificationManagerCompat.from(context)
    private var posted = emptySet<String>()

    fun post(
        message: Event.Notification,
        senderName: String,
        roundAvatar: Boolean,
        mayAnswer: Boolean,
    ) {
        if (!mayPost()) return
        if (message.invite) {
            invited(message, senderName)
            return
        }
        val place = Place(message.roomId, message.threadId)
        val tag = tag(place)
        val sender = Person.Builder()
            .setKey(message.senderId)
            .setName(senderName)
            .setIcon(message.avatar?.let { shaped(it.bytes, roundAvatar) })
            .build()
        val style = (shown(tag) ?: MessagingStyle(Person.Builder().setName("You").build()))
            .addMessage(message.body, System.currentTimeMillis(), sender)
        if (!message.direct) {
            style.conversationTitle = message.roomName
            style.isGroupConversation = true
        }
        manager.notify(tag, MESSAGE, build(place, style, message.quiet, mayAnswer))
    }

    private fun invited(invite: Event.Notification, inviter: String) {
        val notification = NotificationCompat.Builder(context, INVITES)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(if (invite.direct) inviter else invite.roomName)
            .setContentText(if (invite.direct) invite.body else "$inviter: ${invite.body}")
            .setCategory(NotificationCompat.CATEGORY_SOCIAL)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setContentIntent(opening(context, Place(INVITES, null)))
            .setAutoCancel(true)
            .setSilent(invite.quiet)
            .build()
        manager.notify(invite.roomId, INVITE, notification)
    }

    fun answered(place: Place, body: String) {
        val tag = tag(place)
        val style = shown(tag) ?: return
        style.addMessage(body, System.currentTimeMillis(), null as Person?)
        if (mayPost()) manager.notify(tag, MESSAGE, build(place, style, quiet = true, mayAnswer = true))
    }

    fun unknown() {
        if (!mayPost()) return
        val notification = NotificationCompat.Builder(context, MESSAGES)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Something new")
            .setContentText("Open Kova to see it.")
            .setContentIntent(opening(context, null))
            .setAutoCancel(true)
            .build()
        manager.notify(UNKNOWN, MESSAGE, notification)
    }

    fun showOffers(offers: List<OfferNotice>) {
        val ids = offers.mapTo(HashSet()) { it.id }
        (posted - ids).forEach { manager.cancel(it, OFFER) }
        val fresh = offers.filter { it.id !in posted }
        posted = ids
        if (!mayPost()) return
        fresh.forEach { offer ->
            val notification = NotificationCompat.Builder(context, MESSAGES)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(offer.sender)
                .setContentText(offer.text)
                .setCategory(NotificationCompat.CATEGORY_MESSAGE)
                .setContentIntent(opening(context, Place(offer.roomId, null)))
                .setAutoCancel(true)
                .build()
            manager.notify(offer.id, OFFER, notification)
        }
    }

    fun clearUnknown() = manager.cancel(UNKNOWN, MESSAGE)

    fun clear(place: Place) = manager.cancel(tag(place), MESSAGE)

    fun clearAll() {
        manager.activeNotifications
            .filter { it.notification.channelId in setOf(MESSAGES, INVITES) }
            .forEach { manager.cancel(it.tag, it.id) }
    }

    private fun mayPost() = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
        context.checkSelfPermission(POST_NOTIFICATIONS) == PERMISSION_GRANTED

    private fun shown(tag: String): MessagingStyle? = manager.activeNotifications
        .firstOrNull { it.tag == tag }
        ?.let { MessagingStyle.extractMessagingStyleFromNotification(it.notification) }

    private fun build(place: Place, style: MessagingStyle, quiet: Boolean, mayAnswer: Boolean) =
        NotificationCompat.Builder(context, MESSAGES)
            .setSmallIcon(R.drawable.ic_notification)
            .setStyle(style)
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setContentIntent(opening(context, place))
            .setAutoCancel(true)
            .setSilent(quiet)
            .apply { if (mayAnswer) addAction(answer(place)) }
            .addAction(markRead(place))
            .build()

    private fun answer(place: Place): NotificationCompat.Action {
        val intent = MessageActions.answering(context, place)
        return NotificationCompat.Action.Builder(0, "Reply", intent)
            .addRemoteInput(RemoteInput.Builder(MessageActions.BODY).setLabel("Reply").build())
            .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_REPLY)
            .setShowsUserInterface(false)
            .build()
    }

    private fun markRead(place: Place): NotificationCompat.Action {
        val intent = MessageActions.reading(context, place)
        return NotificationCompat.Action.Builder(0, "Mark as read", intent)
            .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_MARK_AS_READ)
            .setShowsUserInterface(false)
            .build()
    }
}

private fun tag(place: Place) = listOfNotNull(place.roomId, place.threadId).joinToString(" ")

private fun shaped(bytes: ByteArray, round: Boolean): IconCompat? {
    val picture = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return null
    val target = createBitmap(AVATAR_SIDE, AVATAR_SIDE, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(target)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    val side = AVATAR_SIDE.toFloat()
    val radius = if (round) side / 2 else side * SQUARE_CORNER
    canvas.drawRoundRect(0f, 0f, side, side, radius, radius, paint)
    paint.xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC_IN)
    canvas.drawBitmap(picture, null, Rect(0, 0, AVATAR_SIDE, AVATAR_SIDE), paint)
    return IconCompat.createWithBitmap(target)
}
