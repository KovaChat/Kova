package dev.alessiodam.kova.chat

import dev.alessiodam.kova.core.MapPlace
import dev.alessiodam.kova.core.MessageWarning
import dev.alessiodam.kova.core.UndecryptableReason
import java.util.Locale

private const val MAP_ZOOM = 16
private const val KILOBYTE = 1024.0
private const val WHOLE_FROM = 10.0
private val Units = listOf("B", "KB", "MB", "GB")

fun undecryptableText(reason: UndecryptableReason) = when (reason) {
    UndecryptableReason.WAITING_FOR_KEY -> "Waiting for the key to this message."
    UndecryptableReason.SENT_BEFORE_YOU_JOINED ->
        "This message was sent before you joined, so you can't read it."
    UndecryptableReason.BACKUP_IS_OFF ->
        "The key to this message is not on this device, and key backup is off."
    UndecryptableReason.IDENTITY_CHANGED ->
        "You can't read this message because the sender's identity changed."
    UndecryptableReason.UNVERIFIED_DEVICE ->
        "You can't read this message because the sender's device is not verified."
    UndecryptableReason.UNKNOWN_DEVICE ->
        "You can't read this message because it comes from an unknown device."
    UndecryptableReason.OWN_DEVICE_UNVERIFIED ->
        "The sender only writes to verified devices. Verify this one in Settings, Encryption."
}

fun warningText(warning: MessageWarning) = when (warning) {
    MessageWarning.NOT_ENCRYPTED -> "This message is not encrypted"
    MessageWarning.UNVERIFIED_PERSON -> "Sent by a person you have not verified"
    MessageWarning.IDENTITY_CHANGED -> "The sender's identity changed since you verified them"
    MessageWarning.UNVERIFIED_DEVICE -> "Sent from a device its owner has not verified"
    MessageWarning.UNKNOWN_DEVICE -> "Sent from an unknown or deleted device"
    MessageWarning.UNCERTAIN_ORIGIN -> "It is not certain who sent this message"
    MessageWarning.WRONG_SENDER -> "The sender does not match the device it came from"
}

fun mapLink(place: MapPlace): String {
    val (latitude, longitude) = place
    return "https://www.openstreetmap.org/?mlat=$latitude&mlon=$longitude" +
        "#map=$MAP_ZOOM/$latitude/$longitude"
}

fun sizeLabel(bytes: ULong?): String {
    var value = bytes?.toDouble() ?: return ""
    var unit = 0
    while (value >= KILOBYTE && unit < Units.lastIndex) {
        value /= KILOBYTE
        unit += 1
    }
    val digits = if (unit == 0 || value >= WHOLE_FROM) 0 else 1
    return "%.${digits}f %s".format(Locale.ENGLISH, value, Units[unit])
}

fun durationLabel(milliseconds: ULong?): String {
    val seconds = (milliseconds ?: 0uL) / 1000uL
    val (hours, minutes) = seconds / 3600uL to seconds / 60uL % 60uL
    val rest = (seconds % 60uL).toString().padStart(2, '0')
    return if (hours > 0uL) {
        "$hours:${minutes.toString().padStart(2, '0')}:$rest"
    } else {
        "$minutes:$rest"
    }
}

fun localPart(userId: String) = userId.removePrefix("@").substringBefore(':')
