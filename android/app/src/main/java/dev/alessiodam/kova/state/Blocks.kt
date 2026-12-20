package dev.alessiodam.kova.state

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import dev.alessiodam.kova.core.BlockLists
import dev.alessiodam.kova.core.Policies

val LocalBlocks = staticCompositionLocalOf<Blocks?> { null }

@Stable
class Blocks {
    private class Known(val lists: BlockLists) {
        val people = HashMap<String, String?>()
        val rooms = HashMap<String, String?>()
    }

    private var known by mutableStateOf<Known?>(null)
    var shown by mutableStateOf(emptySet<String>())
        private set

    fun changed(policies: Policies) {
        known = if (policies.rules.isEmpty()) null else Known(BlockLists(policies))
    }

    fun person(userId: String): String? = known?.let { known ->
        known.people.getOrPut(userId) { known.lists.blockedUser(userId) }
    }

    fun room(roomId: String): String? = known?.let { known ->
        known.rooms.getOrPut(roomId) { known.lists.blockedRoom(roomId) }
    }

    fun show(messages: List<String>) {
        shown = shown + messages
    }
}
