package dev.alessiodam.kova.transfers

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.key
import dev.alessiodam.kova.chat.ChatRow
import dev.alessiodam.kova.chat.Start
import dev.alessiodam.kova.chat.Turn
import dev.alessiodam.kova.chat.splitAlbums

@Immutable
data class Spot(val id: String, val turn: Turn, val joined: Boolean = false) {
    val atMs get() = turn.atMs
}

@Immutable
class Placed(
    val rows: List<ChatRow>,
    val below: Map<String, List<Spot>> = emptyMap(),
    val above: List<Spot> = emptyList(),
)

fun placeTransfers(
    rows: List<ChatRow>,
    transfers: List<Spot>,
    reachedStart: Boolean,
    reachedEnd: Boolean,
): Placed {
    if (transfers.isEmpty()) {
        return Placed(rows)
    }
    val messages = rows.filterIsInstance<ChatRow.Text>()
    val below = HashMap<String, MutableList<Spot>>()
    val above = mutableListOf<Spot>()
    val start = rows.getOrNull(rows.indexOfFirst { it is ChatRow.Text } - 1)
    transfers.sortedBy { it.atMs }.forEach { spot ->
        val before = messages.lastOrNull { it.message.timestampMs <= spot.atMs }
        when {
            before == null && !reachedStart -> Unit
            before == null && start == null -> above += spot
            before == null -> below.getOrPut(checkNotNull(start).key, ::mutableListOf) += spot
            reachedEnd || before !== messages.last() ->
                below.getOrPut(before.key, ::mutableListOf) += spot
        }
    }
    val parted = rows.toMutableList().also { splitAlbums(it, below.keys) }
    return grouped(parted, below, above)
}

private fun grouped(
    rows: List<ChatRow>,
    below: Map<String, List<Spot>>,
    above: List<Spot>,
): Placed {
    var card: Turn? = null
    val join = { spots: List<Spot>, before: Turn? ->
        card = before
        spots.map { spot ->
            val joined = card?.continuesWith(spot.turn) == true
            card = spot.turn
            spot.copy(joined = joined)
        }
    }
    val first = join(above, null)
    val cards = HashMap<String, List<Spot>>()
    val shown = rows.map { row ->
        val next = (row as? ChatRow.Text)?.let { after(card, it) } ?: row
        card = null
        below[row.key]?.let { spots ->
            cards[row.key] = join(spots, (row as? ChatRow.Text)?.let { Turn(it.message) })
        }
        next
    }
    return Placed(shown, cards, first)
}

private fun after(card: Turn?, row: ChatRow.Text): ChatRow.Text {
    val message = row.message
    val start = when {
        card == null -> return row
        row.unreadStart || message.reply != null || !card.continuesWith(Turn(message)) -> Start.Group
        else -> Start.Same
    }
    return row.copy(start = start)
}
