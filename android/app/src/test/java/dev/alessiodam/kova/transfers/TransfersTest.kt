package dev.alessiodam.kova.transfers

import dev.alessiodam.kova.chat.Album
import dev.alessiodam.kova.chat.ChatRow
import dev.alessiodam.kova.chat.Start
import dev.alessiodam.kova.chat.Turn
import dev.alessiodam.kova.chat.joinAlbums
import dev.alessiodam.kova.core.AlbumPart
import dev.alessiodam.kova.core.Transfer
import dev.alessiodam.kova.core.TransferStage
import dev.alessiodam.kova.sampleMessage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TransfersTest {
    private fun transfer(stage: TransferStage, incoming: Boolean = false, id: String = "a") =
        Transfer(id, "@bob:localhost", "tape.wav", 2000uL, incoming, 7uL, stage)

    private fun after(vararg stages: TransferStage, incoming: Boolean = false) =
        stages.fold(emptyList<Entry>()) { entries, stage -> follow(entries, transfer(stage, incoming)) }

    private fun row(id: String, minutes: Int, start: Start) =
        ChatRow.Text(sampleMessage(id, "Bob", minutes), id, "", null, start)

    private val rows = listOf(row("a", 0, Start.Group), row("b", 2, Start.Same), row("c", 4, Start.Same))

    private fun spot(minutes: Int, sender: String = "Alice") =
        Spot("$minutes", Turn(sampleMessage("x", sender, minutes)))

    private fun List<ChatRow>.starts() = map { (it as ChatRow.Text).start }

    @Test
    fun aTransferHangsBelowTheLastMessageBeforeIt() {
        val placed = placeTransfers(rows, listOf(spot(9), spot(3), spot(2)), true, true)
        assertEquals(setOf("b", "c"), placed.below.keys)
        assertEquals(listOf("2", "3"), placed.below.getValue("b").map { it.id })
        assertEquals(listOf(Start.Group, Start.Same, Start.Group), placed.rows.starts())
    }

    @Test
    fun aTransferOutsideTheLoadedHistoryWaits() {
        val early = listOf(spot(-5))
        assertTrue(placeTransfers(rows, early, false, true).above.isEmpty())
        assertEquals(early, placeTransfers(rows, early, true, true).above)
        val day = ChatRow.Day("day", "Today")
        assertEquals(setOf("day"), placeTransfers(listOf(day) + rows, early, true, true).below.keys)
        assertEquals(early, placeTransfers(emptyList(), early, true, true).above)
        assertTrue(placeTransfers(rows, listOf(spot(9)), true, false).below.isEmpty())
    }

    @Test
    fun whoSentWhatStaysClearAroundCards() {
        val between = placeTransfers(rows, listOf(spot(1), spot(1, "Bob")), true, true)
        assertEquals(listOf(false, false), between.below.getValue("a").map { it.joined })
        assertEquals(listOf(Start.Group, Start.Same, Start.Same), between.rows.starts())
        val own = placeTransfers(rows, listOf(spot(1, "Bob"), spot(3), spot(4), spot(20, "Bob")), true, true)
        assertTrue(own.below.getValue("a").single().joined)
        assertEquals(listOf(false), own.below.getValue("b").map { it.joined })
        assertEquals(listOf(false, false), own.below.getValue("c").map { it.joined })
        assertEquals(listOf(Start.Group, Start.Same, Start.Group), own.rows.starts())
        val first = placeTransfers(rows, listOf(spot(-2), spot(-1)), true, true)
        assertEquals(listOf(false, true), first.above.map { it.joined })
        val answered = listOf(rows[0], row("b", 2, Start.Group))
        val same = placeTransfers(answered, listOf(spot(1, "Bob")), true, true)
        assertEquals(listOf(Start.Group, Start.Same), same.rows.starts())
    }

    @Test
    fun anAlbumEndsWhereACardStands() {
        val parts = listOf(AlbumPart.FIRST, AlbumPart.MIDDLE, AlbumPart.MIDDLE, AlbumPart.LAST)
        val album = parts.mapIndexedTo(mutableListOf<ChatRow>()) { index, part ->
            row("$index", index, Start.Same).let { it.copy(message = it.message.copy(album = part)) }
        }
        joinAlbums(album)
        val split = { minutes: Int ->
            placeTransfers(album, listOf(spot(minutes)), true, true).rows.map { shown ->
                ((shown as ChatRow.Text).album as? Album.Head)?.members?.map { it.key }
            }
        }
        assertEquals(listOf(listOf("0", "1"), null, listOf("2", "3"), null), split(1))
        assertEquals(listOf(null, listOf("1", "2", "3"), null, null), split(0))
        assertEquals(listOf(listOf("0", "1", "2", "3"), null, null, null), split(3))
    }

    @Test
    fun aCancelledTransferOnlyStaysWhenItHadStarted() {
        val cancelled = TransferStage.Cancelled
        assertTrue(after(TransferStage.Offered, cancelled).isEmpty())
        val started = after(TransferStage.Offered, TransferStage.Connecting, cancelled)
        assertEquals(cancelled, started.single().transfer.stage)
    }

    @Test
    fun onlyTheSenderSeesThatAnOfferExpired() {
        val stages = arrayOf(TransferStage.Offered, TransferStage.Expired)
        assertTrue(after(*stages, incoming = true).isEmpty())
        assertEquals(1, after(*stages).size)
    }

    @Test
    fun aReceivedFileOffersWhatStillWorks() {
        val entry = Entry(transfer(TransferStage.Finished("/cache/file"), incoming = true))
        assertTrue(entry.working)
        val gone = entry.copy(saving = Saving.Gone)
        assertFalse(gone.working)
        assertTrue(statusOf(gone, false, "Bob").actions.isEmpty())
        val failed = entry.copy(saving = Saving.Failed)
        assertEquals(listOf(TransferAction.Retry), statusOf(failed, false, "Bob").actions)
    }

    @Test
    fun aRunningTransferShowsHowFarItIs() {
        val running = Entry(transfer(TransferStage.Running(500uL)))
        assertEquals(0.25f, statusOf(running, false, "Bob").progress)
    }
}
