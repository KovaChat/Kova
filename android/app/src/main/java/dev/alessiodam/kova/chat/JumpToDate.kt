package dev.alessiodam.kova.chat

import android.view.ContextThemeWrapper
import android.widget.DatePicker
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import dev.alessiodam.kova.R
import dev.alessiodam.kova.core.DateAnswer
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.jumpTo
import dev.alessiodam.kova.ui.Prompt
import dev.alessiodam.kova.ui.Text
import java.time.LocalDate
import java.time.ZoneId

@Stable
class DateSearch(val roomId: String) {
    var date by mutableStateOf<LocalDate>(LocalDate.now())
        private set
    var looking by mutableStateOf(false)
        private set
    var problem by mutableStateOf<String?>(null)
        private set

    fun choose(day: LocalDate) {
        date = day
        problem = null
    }

    fun start() {
        looking = true
        problem = null
    }

    fun ended(reason: String) {
        looking = false
        problem = reason
    }
}

fun dayIn(zone: ZoneId, date: LocalDate): Pair<ULong, ULong> {
    val midnight = { day: LocalDate ->
        day.atStartOfDay(zone).toInstant().toEpochMilli().coerceAtLeast(0).toULong()
    }
    return midnight(date) to midnight(date.plusDays(1))
}

fun AppState.dateFound(roomId: String, found: DateAnswer) {
    val search = (overlay as? Overlay.JumpToDate)?.search
        ?.takeIf { it.roomId == roomId && it.looking } ?: return
    when (found) {
        is DateAnswer.Loaded -> {
            val eventId = found.value
            if (eventId == null) {
                search.ended("Nothing was sent on that day.")
            } else {
                overlay = null
                jumpTo(roomId, eventId)
            }
        }
        is DateAnswer.Failed -> search.ended(found.problem.message)
    }
}

@Composable
fun DatePrompt(state: AppState, search: DateSearch, onClose: () -> Unit) = Prompt(
    "Jump to a date",
    "Jump",
    {
        val (from, until) = dayIn(ZoneId.systemDefault(), search.date)
        search.start()
        state.client.room(RoomCommand.FindDate(search.roomId, from, until))
    },
    onClose,
    hint = "Opens the first message of that day.",
    enabled = !search.looking,
    error = search.problem,
) {
    AndroidView(
        { context ->
            DatePicker(ContextThemeWrapper(context, R.style.DateColors)).apply {
                maxDate = System.currentTimeMillis()
                val shown = search.date
                init(shown.year, shown.monthValue - 1, shown.dayOfMonth) { _, year, month, day ->
                    search.choose(LocalDate.of(year, month + 1, day))
                }
            }
        },
        Modifier.fillMaxWidth(),
    )
    if (search.looking) {
        Text("Looking for the first message of that day")
    }
}
