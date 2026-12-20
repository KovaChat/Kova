package dev.alessiodam.kova.calls

import androidx.compose.runtime.Immutable
import java.util.Locale

private const val LONGEST_MS = 15_000L
private const val SHORTEST_MS = 200L
private const val WINDOW_MS = 30_000L
private const val SECOND_MS = 1_000f

@Immutable
data class Part(val start: Long, val end: Long) {
    val length get() = end - start

    fun movedBy(ms: Long) = Part(start + ms, end + ms)
}

enum class Grip(val label: String) {
    Start("Start"),
    Middle("Chosen part"),
    End("End"),
}

@Immutable
data class Cut(val duration: Long, val window: Part, val part: Part) {
    val isLong get() = duration > WINDOW_MS

    fun at(grip: Grip) = if (grip == Grip.End) part.end else part.start

    fun drag(grip: Grip, to: Long): Cut = when (grip) {
        Grip.Start -> {
            val latest = (part.end - SHORTEST_MS).coerceAtLeast(window.start)
            val earliest = (part.end - LONGEST_MS).coerceIn(window.start, latest)
            copy(part = part.copy(start = to.coerceIn(earliest, latest)))
        }
        Grip.End -> {
            val earliest = (part.start + SHORTEST_MS).coerceAtMost(window.end)
            val latest = (part.start + LONGEST_MS).coerceIn(earliest, window.end)
            copy(part = part.copy(end = to.coerceIn(earliest, latest)))
        }
        Grip.Middle -> {
            val start = to.coerceIn(window.start, window.end - part.length)
            copy(part = part.movedBy(start - part.start))
        }
    }

    fun showFrom(ms: Long): Cut {
        val by = ms.coerceIn(0, duration - window.length) - window.start
        return copy(window = window.movedBy(by), part = part.movedBy(by))
    }
}

fun cutOf(duration: Long) = Cut(
    duration,
    Part(0, duration.coerceAtMost(WINDOW_MS)),
    Part(0, duration.coerceAtMost(LONGEST_MS)),
)

fun secondsLabel(ms: Long): String = "%.1f s".format(Locale.ENGLISH, ms / SECOND_MS)

fun gripAt(x: Float, start: Float, end: Float, touch: Float): Grip? {
    val inside = minOf(touch / 2, (end - start) / 4)
    val outside = touch - inside
    return when {
        x in start - outside..start + inside -> Grip.Start
        x in end - inside..end + outside -> Grip.End
        x in start..end -> Grip.Middle
        else -> null
    }
}

fun bars(peaks: List<Float>, duration: Long, shown: Part, count: Int): List<Float> {
    if (peaks.isEmpty() || duration <= 0) {
        return emptyList()
    }
    val first = shown.start.toFloat() / duration * peaks.size
    val width = shown.length.toFloat() / duration * peaks.size / count
    return List(count) { index ->
        val from = (first + index * width).toInt().coerceAtMost(peaks.lastIndex)
        val until = (first + (index + 1) * width).toInt().coerceIn(from + 1, peaks.size)
        (from until until).maxOf { peaks[it] }.coerceIn(0f, 1f)
    }
}
