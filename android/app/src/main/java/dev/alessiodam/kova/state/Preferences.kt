package dev.alessiodam.kova.state

import android.content.Context
import android.text.format.DateFormat
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.core.content.edit

private const val ASKED_TO_NOTIFY = "asked_to_notify"
private const val CRASH_REPORTS = "problem_reports"
private const val EXITS_SEEN_AT = "exits_seen_at"
private const val DISMISSED_VERSION = "dismissed_version"

val LocalPreferences = staticCompositionLocalOf<Preferences?> { null }

data class Choices(
    val notifications: Boolean = true,
    val push: Boolean = true,
    val quietBesideComputer: Boolean = true,
    val readReceipts: Boolean = true,
    val typingNotices: Boolean = true,
    val alwaysRemovesLocation: Boolean = false,
    val hidesAddress: Boolean = false,
    val hidesAddressInCalls: Boolean = false,
    val clock24h: Boolean = true,
    val compact: Boolean = false,
    val showAvatars: Boolean = true,
    val roundAvatars: Boolean = false,
    val showRoomChanges: Boolean = true,
    val animateGifs: Boolean = true,
    val animations: Boolean = true,
    val muteSounds: Boolean = true,
    val showUnjoinedRooms: Boolean = true,
    val hideMutedRooms: Boolean = false,
    val linkPreviews: Boolean = true,
    val encryptedLinkPreviews: Boolean = false,
    val noiseSuppression: Boolean = true,
    val versionNotices: Boolean = true,
    val inputVolume: Int = 100,
    val outputVolume: Int = 100,
)

@Stable
class Preferences(context: Context) {
    private val file = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
    var now by mutableStateOf(load(Choices(clock24h = DateFormat.is24HourFormat(context))))
        private set
    var askedToNotify by mutableStateOf(file.getBoolean(ASKED_TO_NOTIFY, false))
        private set

    var crashReports by mutableStateOf(
        if (file.contains(CRASH_REPORTS)) file.getBoolean(CRASH_REPORTS, false) else null,
    )
        private set

    val exitsSeenAt get() = file.getLong(EXITS_SEEN_AT, Long.MAX_VALUE)

    fun shareCrashReports(share: Boolean) {
        crashReports = share
        file.edit { putBoolean(CRASH_REPORTS, share) }
        exitsSeen(System.currentTimeMillis())
    }

    fun exitsSeen(at: Long) = file.edit { putLong(EXITS_SEEN_AT, at) }

    fun notifyAsked() {
        askedToNotify = true
        file.edit { putBoolean(ASKED_TO_NOTIFY, true) }
    }

    var dismissedVersion by mutableStateOf(file.getString(DISMISSED_VERSION, null))
        private set

    fun dismissVersion(version: String) {
        dismissedVersion = version
        file.edit { putString(DISMISSED_VERSION, version) }
    }

    fun change(update: (Choices) -> Choices) {
        now = update(now)
        file.edit {
            putBoolean("notifications", now.notifications)
            putBoolean("push", now.push)
            putBoolean("quiet_beside_computer", now.quietBesideComputer)
            putBoolean("read_receipts", now.readReceipts)
            putBoolean("typing_notices", now.typingNotices)
            putBoolean("always_removes_location", now.alwaysRemovesLocation)
            putBoolean("hides_address", now.hidesAddress)
            putBoolean("hides_address_in_calls", now.hidesAddressInCalls)
            putBoolean("clock_24h", now.clock24h)
            putBoolean("compact", now.compact)
            putBoolean("show_avatars", now.showAvatars)
            putBoolean("round_avatars", now.roundAvatars)
            putBoolean("show_room_changes", now.showRoomChanges)
            putBoolean("animate_gifs", now.animateGifs)
            putBoolean("animations", now.animations)
            putBoolean("mute_sounds", now.muteSounds)
            putBoolean("show_unjoined_rooms", now.showUnjoinedRooms)
            putBoolean("hide_muted_rooms", now.hideMutedRooms)
            putBoolean("link_previews", now.linkPreviews)
            putBoolean("encrypted_link_previews", now.encryptedLinkPreviews)
            putBoolean("noise_suppression", now.noiseSuppression)
            putBoolean("version_notices", now.versionNotices)
            putInt("input_volume", now.inputVolume)
            putInt("output_volume", now.outputVolume)
        }
    }

    private fun load(given: Choices) = Choices(
        notifications = file.getBoolean("notifications", given.notifications),
        push = file.getBoolean("push", given.push),
        quietBesideComputer =
            file.getBoolean("quiet_beside_computer", given.quietBesideComputer),
        readReceipts = file.getBoolean("read_receipts", given.readReceipts),
        typingNotices = file.getBoolean("typing_notices", given.typingNotices),
        alwaysRemovesLocation =
            file.getBoolean("always_removes_location", given.alwaysRemovesLocation),
        hidesAddress = file.getBoolean("hides_address", given.hidesAddress),
        hidesAddressInCalls = file.getBoolean("hides_address_in_calls", given.hidesAddressInCalls),
        clock24h = file.getBoolean("clock_24h", given.clock24h),
        compact = file.getBoolean("compact", given.compact),
        showAvatars = file.getBoolean("show_avatars", given.showAvatars),
        roundAvatars = file.getBoolean("round_avatars", given.roundAvatars),
        showRoomChanges = file.getBoolean("show_room_changes", given.showRoomChanges),
        animateGifs = file.getBoolean("animate_gifs", given.animateGifs),
        animations = file.getBoolean("animations", given.animations),
        muteSounds = file.getBoolean("mute_sounds", given.muteSounds),
        showUnjoinedRooms = file.getBoolean("show_unjoined_rooms", given.showUnjoinedRooms),
        hideMutedRooms = file.getBoolean("hide_muted_rooms", given.hideMutedRooms),
        linkPreviews = file.getBoolean("link_previews", given.linkPreviews),
        encryptedLinkPreviews =
            file.getBoolean("encrypted_link_previews", given.encryptedLinkPreviews),
        noiseSuppression = file.getBoolean("noise_suppression", given.noiseSuppression),
        versionNotices = file.getBoolean("version_notices", given.versionNotices),
        inputVolume = file.getInt("input_volume", given.inputVolume),
        outputVolume = file.getInt("output_volume", given.outputVolume),
    )
}
