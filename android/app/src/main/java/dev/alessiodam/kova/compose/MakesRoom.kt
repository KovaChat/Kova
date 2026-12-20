package dev.alessiodam.kova.compose

import androidx.compose.animation.core.animate
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.node.LayoutModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.unit.Constraints
import dev.alessiodam.kova.ui.Motion
import dev.alessiodam.kova.ui.moves
import kotlin.math.roundToInt
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

private const val LONGEST_WAIT_MS = 300L

data class Step(val count: Int = 0, val sends: Boolean = false)

class Room(val glides: () -> Boolean, val messageShown: suspend () -> Unit)

fun Modifier.makesRoom(room: Room, step: Step) = this then RoomElement(room, step)

private data class RoomElement(val room: Room, val step: Step) : ModifierNodeElement<RoomNode>() {
    override fun create() = RoomNode(room, step)

    override fun update(node: RoomNode) = node.update(room, step)

    override fun InspectorInfo.inspectableProperties() {
        name = "makesRoom"
    }
}

private class RoomNode(private var room: Room, private var step: Step) :
    Modifier.Node(),
    LayoutModifierNode {
    private var height: Int? = null
    private var moved = false
    private var rest by mutableFloatStateOf(0f)
    private var gliding: Job? = null

    fun update(next: Room, nextStep: Step) {
        if (next !== room) {
            gliding?.cancel()
            rest = 0f
            moved = false
        } else if (nextStep != step) {
            moved = true
        }
        room = next
        step = nextStep
    }

    override fun MeasureScope.measure(measurable: Measurable, constraints: Constraints) =
        measurable.measure(constraints).let { placeable ->
            val grown = placeable.height - (height ?: placeable.height)
            height = placeable.height
            val glides = moved && grown != 0 && coroutineScope.coroutineContext.moves
            moved = false
            if (glides && Snapshot.withoutReadObservation(room.glides)) {
                glide(rest - grown)
            }
            val shown = placeable.height + rest.roundToInt()
            layout(placeable.width, shown) { placeable.place(0, shown - placeable.height) }
        }

    private fun glide(from: Float) {
        rest = from
        val waits = room.messageShown.takeIf { step.sends }
        val millis = if (step.sends) Motion.ROW_MS else Motion.BAR_MS
        gliding?.cancel()
        gliding = coroutineScope.launch {
            waits?.let { withTimeoutOrNull(LONGEST_WAIT_MS) { it() } }
            animate(from, 0f, animationSpec = Motion.quick(millis)) { value, _ -> rest = value }
        }
    }
}
