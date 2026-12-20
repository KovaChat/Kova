package dev.alessiodam.kova.calls

import androidx.compose.runtime.Immutable
import dev.alessiodam.kova.core.CallParticipant
import dev.alessiodam.kova.core.CallState
import dev.alessiodam.kova.core.MediaRef

@Immutable
data class Voice(
    val speaking: Boolean,
    val muted: Boolean,
    val deafened: Boolean,
    val camera: Boolean,
    val screenShare: Boolean,
    val sound: String?,
)

@Immutable
data class Tile(
    val key: String,
    val device: String,
    val userId: String,
    val name: String,
    val avatar: MediaRef?,
    val voice: Voice?,
    val feed: String?,
    val screen: Boolean,
    val own: Boolean,
)

data class Grid(val columns: Int, val rows: Int)

fun voiceOf(devices: List<CallParticipant>): Voice? = devices.takeIf { it.isNotEmpty() }?.let {
    Voice(
        speaking = devices.any { it.speaking },
        muted = devices.all { it.muted },
        deafened = devices.all { it.deafened },
        camera = devices.any { it.camera },
        screenShare = devices.any { it.screenShare },
        sound = devices.firstNotNullOfOrNull { it.sound },
    )
}

fun screenKey(device: String) = "screen:$device"

fun tiles(state: CallState): List<Tile> {
    val people = state.participants.map { person ->
        Tile(
            "device:${person.device}",
            person.device,
            person.userId,
            person.name,
            person.avatar,
            voiceOf(listOf(person)),
            state.videos.firstOrNull { !it.isScreen() && it.device() == person.device }?.id(),
            screen = false,
            own = person.own,
        )
    }
    val screens = state.videos.filter { it.isScreen() && !it.isOwn() }.map { feed ->
        Tile(
            screenKey(feed.device()),
            feed.device(),
            feed.userId(),
            feed.name(),
            state.participants.firstOrNull { it.device == feed.device() }?.avatar,
            voice = null,
            feed.id(),
            screen = true,
            own = false,
        )
    }
    val watched = screens.mapTo(HashSet()) { it.device }
    val offered = state.participants
        .filter { it.screenShare && !it.own && it.device !in watched }
        .map { person ->
            Tile(
                screenKey(person.device),
                person.device,
                person.userId,
                person.name,
                person.avatar,
                voice = null,
                feed = null,
                screen = true,
                own = false,
            )
        }
    return people + screens + offered
}

fun gridFor(count: Int, width: Float, height: Float): Grid {
    val options = (1..count.coerceAtLeast(1)).map { columns ->
        Grid(columns, (count.coerceAtLeast(1) + columns - 1) / columns)
    }
    return options.maxBy { grid ->
        val tileWidth = width / grid.columns
        val tileHeight = height / grid.rows
        minOf(tileWidth, tileHeight) / maxOf(tileWidth, tileHeight).coerceAtLeast(1f) *
            (tileWidth * tileHeight)
    }
}

fun callLength(seconds: Long): String {
    val rest = "%02d".format(seconds % 60)
    val minutes = seconds / 60 % 60
    val hours = seconds / 3600
    return if (hours > 0) "$hours:%02d:$rest".format(minutes) else "$minutes:$rest"
}
