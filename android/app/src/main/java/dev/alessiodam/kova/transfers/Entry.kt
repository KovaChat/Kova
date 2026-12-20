package dev.alessiodam.kova.transfers

import android.net.Uri
import androidx.compose.runtime.Immutable
import dev.alessiodam.kova.chat.Turn
import dev.alessiodam.kova.chat.sizeLabel
import dev.alessiodam.kova.core.Transfer
import dev.alessiodam.kova.core.TransferStage

const val OTHER_DEVICE = "Your other device"

sealed interface Saving {
    data object Working : Saving
    data object Failed : Saving
    data object Gone : Saving
    data class Done(val address: Uri) : Saving
}

@Immutable
data class Entry(
    val transfer: Transfer,
    val started: Boolean = false,
    val saving: Saving = Saving.Working,
    val reading: Boolean = false,
) {
    val id get() = transfer.id
    val working
        get() = when (transfer.stage) {
            TransferStage.Offered -> !transfer.incoming
            TransferStage.Connecting, is TransferStage.Running -> true
            is TransferStage.Finished -> transfer.incoming && saving == Saving.Working
            else -> false
        }
    val ended get() = !working && transfer.stage != TransferStage.Offered
}

fun Entry.turn(own: String) =
    Turn(if (transfer.incoming) transfer.userId else own, transfer.atMs)

enum class TransferAction(val label: String) {
    Save("Save"),
    Decline("Decline"),
    Cancel("Cancel"),
    Open("Open"),
    Retry("Try again"),
}

data class TransferStatus(
    val text: String,
    val actions: List<TransferAction> = emptyList(),
    val progress: Float? = null,
    val failed: Boolean = false,
)

fun follow(entries: List<Entry>, next: Transfer): List<Entry> {
    val known = entries.firstOrNull { it.id == next.id }
    val started = known?.started == true ||
        next.stage == TransferStage.Connecting || next.stage is TransferStage.Running
    val vanishes = when (next.stage) {
        TransferStage.Cancelled -> !started
        TransferStage.Expired -> next.incoming
        else -> false
    }
    return when {
        vanishes -> entries - listOfNotNull(known).toSet()
        known == null -> entries + Entry(next, started)
        else -> entries.map {
            if (it === known) it.copy(transfer = next, started = started) else it
        }
    }
}

fun statusOf(entry: Entry, toSelf: Boolean, person: String): TransferStatus {
    val transfer = entry.transfer
    val name = if (toSelf) OTHER_DEVICE else person
    val cancel = listOf(TransferAction.Cancel)
    return when (val stage = transfer.stage) {
        TransferStage.Offered -> when {
            entry.reading -> TransferStatus("Reading the file")
            transfer.incoming -> TransferStatus(
                "Wants to send you this file",
                listOf(TransferAction.Save, TransferAction.Decline),
            )
            else -> TransferStatus(
                "Waiting for ${if (toSelf) OTHER_DEVICE.replaceFirstChar(Char::lowercase) else name}",
                cancel,
            )
        }
        TransferStage.Connecting -> TransferStatus("Connecting", cancel)
        is TransferStage.Running -> TransferStatus(
            "${sizeLabel(stage.done)} of ${sizeLabel(transfer.size)}",
            cancel,
            if (transfer.size == 0uL) 0f else stage.done.toFloat() / transfer.size.toFloat(),
        )
        is TransferStage.Finished -> if (transfer.incoming) savedStatus(entry.saving) else TransferStatus("Received")
        TransferStage.Declined ->
            TransferStatus(if (transfer.incoming) "You declined this file" else "$name declined this file")
        TransferStage.Cancelled -> TransferStatus("Cancelled")
        TransferStage.Expired -> TransferStatus(
            "No answer from $name." + if (toSelf) "" else " Upload the file instead.",
        )
        is TransferStage.Failed -> TransferStatus(stage.value, failed = true)
    }
}

private fun savedStatus(saving: Saving) = when (saving) {
    Saving.Working -> TransferStatus("Saving")
    is Saving.Done -> TransferStatus("Saved", listOf(TransferAction.Open))
    Saving.Gone -> TransferStatus("The file is not on this phone any more.")
    Saving.Failed -> TransferStatus(
        "Couldn't save the file. Check the free space of your phone.",
        listOf(TransferAction.Retry),
        failed = true,
    )
}
