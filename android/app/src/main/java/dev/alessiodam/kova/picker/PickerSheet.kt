package dev.alessiodam.kova.picker

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import dev.alessiodam.kova.core.Emoji
import dev.alessiodam.kova.core.Gif
import dev.alessiodam.kova.core.Sticker
import dev.alessiodam.kova.core.toneSample
import dev.alessiodam.kova.packs.CopySource
import dev.alessiodam.kova.packs.sourceOf
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Choices
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.SheetTitle

private const val HEIGHT = 0.78f
private const val SHORT_HEIGHT = 1f
private const val SHORT_WINDOW = 480
private const val TONES = 6
private const val PICKER = "picker"

enum class PickerTab(val label: String, val hint: String) {
    Emoji("Emoji", "Search emoji"),
    Gifs("GIFs", "Search GIFs"),
    Stickers("Stickers", "Search stickers"),
}

class PickerTarget(
    val emoji: (Emoji) -> Unit,
    val gif: ((Gif, GifView) -> Unit)? = null,
    val sticker: ((Sticker) -> Unit)? = null,
    val remove: (() -> Unit)? = null,
    val picked: () -> Unit = {},
)

@Composable
fun PickerSheet(
    emoji: EmojiModel,
    gifs: GifModel,
    target: PickerTarget,
    onCopy: (CopySource) -> Unit,
    onClosed: () -> Unit,
) {
    var tab by rememberSaveable { mutableStateOf(PickerTab.Emoji) }
    var gifView by rememberSaveable { mutableStateOf(GifView.Favorites) }
    var tones by remember { mutableStateOf(false) }
    var held by remember { mutableStateOf<Emoji?>(null) }
    var heldGif by remember { mutableStateOf<Gif?>(null) }
    var tagging by remember { mutableStateOf(false) }
    val tabs = PickerTab.entries.filter {
        it == PickerTab.Emoji || it == PickerTab.Gifs && target.gif != null ||
            it == PickerTab.Stickers && target.sticker != null
    }
    val search = rememberTextFieldState()
    val query = search.text.toString()
    LaunchedEffect(Unit) { emoji.ensurePacks() }
    val short = LocalConfiguration.current.screenHeightDp < SHORT_WINDOW
    val kept = rememberSaveableStateHolder()
    val height = Modifier.fillMaxHeight(if (short) SHORT_HEIGHT else HEIGHT)
    Sheet(onClosed, scrolls = false) { sheet ->
        val menu = held
        val menuGif = heldGif
        if (menu != null || menuGif != null) {
            Column(height.verticalScroll(rememberScrollState())) {
                when {
                    menu != null -> EmojiMenu(emoji, menu, { sheet.step { onCopy(it) } }) { held = null }
                    menuGif != null && tagging -> TagGif(gifs, menuGif) { tagging = false }
                    menuGif != null -> GifMenu(gifs, menuGif, { tagging = true }) { heldGif = null }
                }
            }
            return@Sheet
        }
        kept.SaveableStateProvider(PICKER) {
            Column(
                height,
                verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
            ) {
                if (tabs.size > 1) {
                    Choices(tabs.map { it.label }, tabs.indexOf(tab)) { tab = tabs[it] }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Field(
                        search,
                        if (tab == PickerTab.Gifs) gifView.hint else tab.hint,
                        Modifier.weight(1f),
                        keyboard = Keyboards.Search,
                        icon = Icons.Search,
                    )
                    if (tab == PickerTab.Emoji) {
                        target.remove?.let {
                            IconButton(Icons.Delete, "Remove the emoji", { sheet.close(it) })
                        }
                        IconButton(Icons.Account, "Skin tone", { tones = !tones }, selected = tones)
                    }
                }
                if (tones && tab == PickerTab.Emoji) {
                    ToneRow {
                        emoji.setTone(it)
                        tones = false
                    }
                }
                Box(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                ) {
                    when (tab) {
                        PickerTab.Emoji -> EmojiGrid(
                            emoji,
                            query,
                            { picked ->
                                emoji.used(picked)
                                target.emoji(picked)
                                sheet.close(target.picked)
                            },
                            { held = it },
                        )
                        PickerTab.Gifs -> GifGrid(
                            gifs,
                            gifView,
                            { gifView = it },
                            query,
                            search::setTextAndPlaceCursorAtEnd,
                            { gif -> sheet.close { target.gif?.invoke(gif, gifView) } },
                            { heldGif = it },
                        )
                        PickerTab.Stickers -> StickerGrid(
                            emoji,
                            query,
                            { sticker -> sheet.close { target.sticker?.invoke(sticker) } },
                            { held = it.emoji },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ToneRow(onPick: (UByte) -> Unit) {
    val samples = remember { List(TONES) { toneSample(it.toUByte()) } }
    Row(Modifier.fillMaxWidth()) {
        samples.forEachIndexed { tone, sample ->
            Box(Modifier.weight(1f)) {
                EmojiCell(sample, Sizes.AvatarList, { onPick(tone.toUByte()) })
            }
        }
    }
}

@Composable
private fun EmojiMenu(
    model: EmojiModel,
    emoji: Emoji,
    onCopy: (CopySource) -> Unit,
    back: () -> Unit,
) {
    val favorite = model.isFavorite(emoji)
    SheetTitle(emoji.shortcode?.let { ":${it.trim(':')}:" } ?: emoji.key, back)
    MenuRow(
        if (favorite) Icons.Star else Icons.StarOutline,
        if (favorite) "Remove from favorites" else "Add to favorites",
        {
            model.setFavorite(emoji, !favorite)
            back()
        },
    )
    if (emoji.media != null) {
        MenuRow(Icons.ImagePlus, "Copy to pack", {
            onCopy(model.sticker(emoji.key)?.let(::sourceOf) ?: sourceOf(emoji))
        }, opens = true)
    }
}

@Composable
private fun GifMenu(model: GifModel, gif: Gif, onTag: () -> Unit, back: () -> Unit) {
    val favorite = model.isFavorite(gif.url)
    SheetTitle("GIF", back)
    MenuRow(
        if (favorite) Icons.Star else Icons.StarOutline,
        if (favorite) "Remove from favorites" else "Add to favorites",
        {
            model.setFavorite(gif, !favorite)
            back()
        },
    )
    if (favorite) {
        MenuRow(Icons.Flag, "Tags", onTag, opens = true)
    }
}
