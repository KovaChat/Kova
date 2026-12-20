package dev.alessiodam.kova.packs

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.EditReport
import dev.alessiodam.kova.core.EmojiCommand
import dev.alessiodam.kova.core.EmojiEvent
import dev.alessiodam.kova.core.EmojiUpload
import dev.alessiodam.kova.core.ManagedPack
import dev.alessiodam.kova.core.PackEdit
import dev.alessiodam.kova.core.PackLibrary
import dev.alessiodam.kova.core.PackRef
import dev.alessiodam.kova.core.shortcodeFromFileName
import dev.alessiodam.kova.ui.Toasts
import java.io.File

@Stable
class PacksModel(private val client: ClientInterface, private val toasts: Toasts) {
    var library by mutableStateOf<PackLibrary?>(null)
        private set
    var progress by mutableStateOf<String?>(null)
        private set
    private var scope: String? = null
    private var open = false

    fun load(room: String?) {
        if (room != scope) {
            library = null
        }
        scope = room
        open = true
        client.emoji(EmojiCommand.LoadLibrary(room))
    }

    fun handle(event: EmojiEvent) {
        when (event) {
            is EmojiEvent.Library -> if (event.scope == scope) library = event.library
            EmojiEvent.PacksChanged -> if (open) client.emoji(EmojiCommand.LoadLibrary(scope))
            is EmojiEvent.Progress ->
                progress = "Uploading ${event.done} of ${event.total}".takeIf { event.done < event.total }
            is EmojiEvent.Edited -> {
                progress = null
                report(event.value)
                if (open) client.emoji(EmojiCommand.LoadLibrary(scope))
            }
            else -> Unit
        }
    }

    fun edit(pack: PackRef, vararg edits: PackEdit) =
        client.emoji(EmojiCommand.EditPack(pack, edits.toList()))

    fun upload(pack: ManagedPack, paths: List<String>) {
        val taken = pack.entries.mapTo(HashSet()) { it.shortcode }
        val uploads = paths.map { path ->
            val code = freeCode(shortcodeFromFileName(File(path).name), taken)
            taken += code
            EmojiUpload(code, path)
        }
        edit(pack.pack, PackEdit.Upload(uploads))
    }

    private fun report(found: EditReport) {
        val lines = buildList {
            found.renamed.forEach { add(":${it.id}: was taken, so it is :${it.name}:.") }
            found.failed.forEach { add("${it.id} failed: ${it.name}.") }
            found.error?.let(::add)
        }
        val text = lines.joinToString(" ")
        if (text.isEmpty()) {
            return
        }
        if (found.failed.isEmpty() && found.error == null) toasts.info(text) else toasts.error(text)
    }
}

fun freeCode(base: String, taken: Set<String>): String = if (base !in taken) {
    base
} else {
    generateSequence(2) { it + 1 }.map { "${base}_$it" }.first { it !in taken }
}
