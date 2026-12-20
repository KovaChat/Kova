package dev.alessiodam.kova.device.notifications

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri

const val OPEN_ROOM = "dev.alessiodam.kova.OPEN_ROOM"
private const val ROOM_SCHEME = "kova-room"

class Place(val roomId: String, val threadId: String?)

fun placeIn(intent: Intent): Place? {
    val address = intent.data?.takeIf { intent.action == OPEN_ROOM } ?: return null
    return Place(address.schemeSpecificPart, address.fragment)
}

fun opening(context: Context, place: Place?): PendingIntent {
    val intent = checkNotNull(
        context.packageManager.getLaunchIntentForPackage(context.packageName),
    ) { "Kova has a main activity" }
    if (place != null) {
        intent.action = OPEN_ROOM
        intent.data = Uri.fromParts(ROOM_SCHEME, place.roomId, place.threadId)
    }
    intent.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
    val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    return PendingIntent.getActivity(context, 0, intent, flags)
}
