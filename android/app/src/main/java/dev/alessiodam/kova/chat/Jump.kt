package dev.alessiodam.kova.chat

import androidx.compose.animation.core.animate
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.ui.Motion
import dev.alessiodam.kova.ui.moves
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private val Arrival = 70.dp

@Stable
class Mark(private val scope: CoroutineScope) {
    var key by mutableStateOf<String?>(null)
        private set
    var strength by mutableFloatStateOf(0f)
        private set
    private var fading: Job? = null

    fun put(on: String) {
        fading?.cancel()
        key = on
        strength = 1f
        fading = scope.launch {
            delay(Motion.MARKED_MS.toLong())
            if (scope.coroutineContext.moves) {
                animate(1f, 0f, animationSpec = Motion.quick(Motion.MARK_FADE_MS)) { value, _ ->
                    strength = value
                }
            } else {
                delay(Motion.MARK_FADE_MS.toLong())
            }
            key = null
        }
    }
}

@Composable
fun Glide.arrival(): (older: Boolean) -> Unit {
    val distance = with(LocalDensity.current) { Arrival.toPx() }
    return { older -> from(if (older) -distance else distance, Motion.ARRIVE_MS) }
}

@Composable
fun jumpTarget(
    glide: Glide,
    newestFirst: List<ChatRow>,
    target: String?,
    leftAt: ULong?,
    actions: ChatActions,
): Mark {
    val scope = rememberCoroutineScope()
    val mark = remember { Mark(scope) }
    val arrive = glide.arrival()
    val index = remember(newestFirst, target) {
        if (target == null) {
            -1
        } else {
            newestFirst.indexOfFirst { it is ChatRow.Text && it.message.id.value == target }
        }
    }
    LaunchedEffect(index >= 0, target) {
        val row = newestFirst.getOrNull(index) as? ChatRow.Text
        if (row != null) {
            val list = glide.list
            val seen = list.layoutInfo.visibleItemsInfo
            val older = when {
                leftAt != null -> row.message.timestampMs < leftAt
                seen.isEmpty() -> true
                else -> index >= seen[seen.size / 2].index
            }
            mark.put(row.key)
            list.scrollToItem(index, -list.layoutInfo.viewportSize.height / 2)
            arrive(older)
            actions.landed()
        } else if (target == null && leftAt != null) {
            arrive(false)
            actions.landed()
        }
    }
    return mark
}
