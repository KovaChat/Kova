package dev.alessiodam.kova.chat

import androidx.compose.animation.core.animate
import androidx.compose.foundation.lazy.LazyListLayoutInfo
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.ui.Motion
import dev.alessiodam.kova.ui.moves
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

@Stable
class Glide(val list: LazyListState, private val scope: CoroutineScope) {
    private var running by mutableStateOf<Any?>(null)
    var shift by mutableFloatStateOf(0f)
        private set

    val runs get() = running != null
    val follows get() = list.firstVisibleItemIndex <= 1 && (runs || !list.isScrollInProgress)
    val atNewest get() = runs ||
        list.firstVisibleItemIndex == 0 && list.firstVisibleItemScrollOffset == 0

    suspend fun toNewest(rowsBefore: Int, sending: Boolean) {
        val before = list.layoutInfo
        if (runs && before.totalItemsCount == rowsBefore) {
            return
        }
        val glides = sending || runs
        val rest = shift
        list.scrollToItem(0)
        if (glides) {
            from(risen(before, list.layoutInfo) + rest, Motion.ROW_MS)
        }
    }

    fun from(distance: Float, millis: Int) {
        if (!scope.coroutineContext.moves) {
            return
        }
        val run = Any()
        running = run
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            try {
                list.scroll {
                    val scrolled = scrollBy(distance)
                    var left = scrolled
                    shift = distance - scrolled
                    animate(1f, 0f, animationSpec = Motion.quick(millis)) { share, _ ->
                        left += scrollBy(scrolled * share - left)
                        shift = (distance - scrolled) * share
                    }
                }
            } finally {
                if (running === run) {
                    running = null
                    shift = 0f
                }
            }
        }
    }
}

private fun risen(before: LazyListLayoutInfo, after: LazyListLayoutInfo): Float {
    val places = after.visibleItemsInfo.associate { it.key to it.offset }
    val known = before.visibleItemsInfo.lastOrNull { it.key in places }
        ?: return after.viewportSize.height.toFloat()
    return (places.getValue(known.key) - known.offset).toFloat()
}
