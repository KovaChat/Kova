package dev.alessiodam.kova.transfers

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.compose.PersonalFiles
import dev.alessiodam.kova.compose.copyForUpload
import dev.alessiodam.kova.compose.examine
import dev.alessiodam.kova.compose.nameOf
import dev.alessiodam.kova.compose.personalFiles
import dev.alessiodam.kova.compose.uploadFolder
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.PersonalDataChoice
import dev.alessiodam.kova.core.Transfer
import dev.alessiodam.kova.core.TransferCommand
import dev.alessiodam.kova.core.TransferStage
import dev.alessiodam.kova.device.TransferService
import dev.alessiodam.kova.device.media.isThere
import dev.alessiodam.kova.device.media.openSaved
import dev.alessiodam.kova.device.media.safeName
import dev.alessiodam.kova.device.media.saveForUser
import dev.alessiodam.kova.device.notifications.OfferNotice
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.ui.Toasts
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val RECEIVED = "received"

private class Sending(val id: String, val userId: String, val file: File)

@Stable
class TransfersModel(
    private val context: Context,
    private val client: ClientInterface,
    private val scope: CoroutineScope,
    private val toasts: Toasts,
    private val userId: String,
    private val decide: suspend (PersonalFiles?, (PersonalDataChoice?) -> Unit) -> Boolean,
    private val isShown: (userId: String) -> Boolean,
    private val onOffers: (List<Transfer>) -> Unit,
) {
    var entries by mutableStateOf(emptyList<Entry>())
        private set
    val working get() = entries.any { it.working }
    private val received = ReceivedFiles(context, userId)
    private val files = HashMap<String, File>()
    private val sending = ArrayDeque<Sending>()
    private val unseen = HashSet<String>()
    private var closed = false
    private var announced: String? = null

    fun send(to: String, address: Uri) {
        val id = "reading ${System.nanoTime()}"
        scope.launch {
            val name = withContext(Dispatchers.IO) { shownName(address) }
            val now = System.currentTimeMillis().toULong()
            val read = Transfer(id, to, name, 0uL, false, now, TransferStage.Offered)
            entries = entries + Entry(read, reading = true)
            keepAlive()
            val file = copyForUpload(context, address)?.let(::File)
            val found = file?.let { examine(it) }
            when {
                file == null -> {
                    val failed = TransferStage.Failed("Couldn't read that file.")
                    entries = follow(entries, read.copy(stage = failed))
                }
                closed -> delete(file)
                else -> {
                    val sent = decide(personalFiles(listOf(found))) {
                        if (!closed) {
                            sending += Sending(id, to, file)
                            client.transfer(TransferCommand.Send(to, file.path, it))
                        }
                    }
                    if (!sent || closed) {
                        entries = entries.filter { it.id != id }
                        delete(file)
                    }
                }
            }
            keepAlive()
        }
    }

    fun remembered(known: List<Transfer>) {
        val ids = known.mapTo(HashSet()) { it.id }
        received.keepOnly(ids)
        val ended = known.map { transfer ->
            val address = received.address(transfer.id)
            Entry(transfer, saving = address?.let(Saving::Done) ?: Saving.Gone)
        }
        entries = ended + entries.filter { it.id !in ids }
    }

    fun changed(transfer: Transfer) {
        if (!transfer.incoming && transfer.id !in files) {
            claimFile(transfer)
        }
        val arrived = entries.none { it.id == transfer.id }
        entries = follow(entries, transfer)
        val offered = transfer.incoming && transfer.stage == TransferStage.Offered
        when {
            !offered -> seen(transfer.id)
            arrived && !isShown(transfer.userId) -> {
                unseen += transfer.id
                tellOffers()
            }
        }
        when (transfer.stage) {
            TransferStage.Offered, TransferStage.Connecting, is TransferStage.Running -> Unit
            is TransferStage.Finished ->
                if (transfer.incoming) save(transfer) else drop(transfer.id)
            else -> drop(transfer.id)
        }
        keepAlive()
    }

    fun seen(id: String) {
        if (unseen.remove(id)) {
            tellOffers()
        }
    }

    fun seenFrom(person: String) =
        entries.filter { it.transfer.userId == person }.forEach { seen(it.id) }

    fun act(entry: Entry, action: TransferAction) {
        val transfer = entry.transfer
        when (action) {
            TransferAction.Save -> accept(transfer.id)
            TransferAction.Decline, TransferAction.Cancel ->
                client.transfer(TransferCommand.End(transfer.id))
            TransferAction.Open -> (entry.saving as? Saving.Done)?.let { open(transfer, it.address) }
            TransferAction.Retry -> save(transfer)
        }
    }

    fun forget(id: String) {
        entries = entries.filter { it.id != id }
        received.forget(id)
        drop(id)
        client.transfer(TransferCommand.Forget(id))
    }

    fun forgetFiles() = received.keepOnly(emptyList())

    fun keepAlive() {
        val names = entries.filter { it.working }.map { it.transfer.name }
        val text = when {
            names.isEmpty() || closed -> null
            names.size == 1 -> names[0]
            else -> "${names.size} files"
        }
        if (text != announced && TransferService.show(context, text)) {
            announced = text
        }
    }

    fun close() {
        closed = true
        entries.filter { it.transfer.stage !is TransferStage.Finished || it.saving == Saving.Failed }
            .forEach { drop(it.id) }
        sending.forEach { delete(it.file) }
        entries = emptyList()
        unseen.clear()
        tellOffers()
        keepAlive()
    }

    private fun tellOffers() = onOffers(entries.filter { it.id in unseen }.map { it.transfer })

    private fun shownName(address: Uri) = try {
        safeName(nameOf(context, address))
    } catch (_: SecurityException) {
        "file"
    }

    private fun accept(id: String) {
        if (id in files) {
            return
        }
        val file = File(uploadFolder(context), RECEIVED)
        files[id] = file
        client.transfer(TransferCommand.Accept(id, file.path))
    }

    private fun claimFile(transfer: Transfer) {
        val index = sending.indexOfFirst { it.userId == transfer.userId }
        if (index >= 0) {
            val sent = sending.removeAt(index)
            files[transfer.id] = sent.file
            entries = entries.filter { it.id != sent.id }
        }
    }

    private fun open(transfer: Transfer, address: Uri) {
        scope.launch {
            if (!isThere(context, address)) {
                saved(transfer.id, Saving.Gone)
            } else if (!openSaved(context, address, transfer.name)) {
                toasts.error("There is no app on this phone that opens this file.")
            }
        }
    }

    private fun save(transfer: Transfer) {
        val file = files[transfer.id] ?: return
        saved(transfer.id, Saving.Working)
        keepAlive()
        scope.launch {
            val address = saveForUser(context, file, transfer.name)
            address?.let { received.keep(transfer.id, it) }
            saved(transfer.id, address?.let(Saving::Done) ?: Saving.Failed)
            if (address != null || closed) {
                drop(transfer.id)
            }
            keepAlive()
        }
    }

    private fun saved(id: String, saving: Saving) {
        entries = entries.map { if (it.id == id) it.copy(saving = saving) else it }
    }

    private fun drop(id: String) {
        files.remove(id)?.let(::delete)
    }

    private fun delete(file: File) {
        scope.launch(Dispatchers.IO) { file.parentFile?.deleteRecursively() }
    }
}

fun AppState.noticesOf(offers: List<Transfer>): List<OfferNotice> = offers.mapNotNull { offer ->
    val own = offer.userId == people.userId
    val room = if (own) MY_DEVICES else rooms.directWith(offer.userId)?.id
    val silent = !preferences.now.notifications || blocks.person(offer.userId) != null
    if (room == null || silent || rooms.isMuted(room)) {
        return@mapNotNull null
    }
    val sender = if (own) OTHER_DEVICE else personName(offer.userId)
    OfferNotice(offer.id, room, sender, "Wants to send you ${offer.name}")
}
