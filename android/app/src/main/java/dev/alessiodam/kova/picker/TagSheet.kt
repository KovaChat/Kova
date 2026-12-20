package dev.alessiodam.kova.picker

import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.Gif
import dev.alessiodam.kova.core.GifCommand
import dev.alessiodam.kova.settings.Group
import dev.alessiodam.kova.settings.SaveField
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.CheckRow
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SheetTitle

@Composable
fun TagGif(model: GifModel, gif: Gif, back: () -> Unit) {
    val input = rememberTextFieldState()
    val library = model.library
    val names = library?.tags().orEmpty()
    val chosen = library?.favorite(gif.url)?.tags.orEmpty().mapNotNull { names.getOrNull(it.toInt()) }
    val typed = input.trimmed()
    SheetTitle("Tags", back)
    val create = {
        if (typed.isNotEmpty()) {
            if (names.any { it.equals(typed, ignoreCase = true) }) {
                val known = names.first { it.equals(typed, ignoreCase = true) }
                model.command(GifCommand.SetTag(known, listOf(gif), true))
            } else {
                model.command(GifCommand.CreateTag(typed, listOf(gif)))
            }
            input.clearText()
        }
    }
    Field(input, "Find or create a tag", onDone = create) { Button("Add", create) }
    if (names.isEmpty()) {
        Note("No tags yet. Type a name to make the first one.")
    }
    names.filter { it.contains(typed, ignoreCase = true) }.forEach { name ->
        CheckRow(name, name in chosen, { on ->
            model.command(GifCommand.SetTag(name, listOf(gif), on))
        })
    }
}

@Composable
fun TagGroup(state: AppState) {
    val library = state.gifs.library ?: return
    val names = library.tags()
    val counts = library.tagCounts()
    var renaming by remember { mutableStateOf<String?>(null) }
    Group("Tags") {
        if (names.isEmpty()) {
            Note("No tags yet. Hold a GIF in the picker to tag it.")
            return@Group
        }
        Note("A hidden tag keeps its GIFs out of your favorites until you pick that tag.")
        names.forEachIndexed { index, name ->
            val hidden = library.isHidden(index.toUShort())
            val count = counts.tagged.getOrNull(index)?.toInt() ?: 0
            ListRow(
                name,
                detail = if (count == 1) "1 GIF" else "$count GIFs",
                color = if (hidden) Palette.Muted else Palette.Text,
            ) {
                IconButton(
                    if (hidden) Icons.EyeOff else Icons.Eye,
                    if (hidden) "Show $name" else "Hide $name",
                    { state.client.gifs(GifCommand.SetTagHidden(name, !hidden)) },
                )
                IconButton(Icons.Edit, "Rename $name", {
                    renaming = name.takeIf { it != renaming }
                }, selected = renaming == name)
                IconButton(Icons.Delete, "Delete $name", {
                    state.overlay = Overlay.Confirm(
                        "Delete the tag $name?",
                        "Delete",
                        "The GIFs stay in your favorites.",
                        danger = true,
                    ) { state.client.gifs(GifCommand.DeleteTag(name)) }
                })
            }
            if (renaming == name) {
                SaveField("Tag name", {
                    state.client.gifs(GifCommand.RenameTag(name, it))
                    renaming = null
                }, given = name)
            }
        }
    }
}
