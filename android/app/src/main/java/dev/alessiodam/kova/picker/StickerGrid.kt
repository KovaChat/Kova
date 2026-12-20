package dev.alessiodam.kova.picker

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.text.Emoticon
import dev.alessiodam.kova.core.Sticker
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SectionLabel

private val CellSize = 88.dp
private val StickerSize = 88.dp

@Composable
fun StickerGrid(
    model: EmojiModel,
    query: String,
    onPick: (Sticker) -> Unit,
    onLongPick: (Sticker) -> Unit,
) {
    val packs = model.packs
    val wanted = query.trim()
    val shown = remember(packs, wanted) {
        packs?.stickers.orEmpty().map { pack ->
            pack.copy(
                stickers = pack.stickers.filter { sticker ->
                    sticker.body.contains(wanted, true) ||
                        sticker.emoji.shortcode.orEmpty().contains(wanted, true)
                },
            )
        }.filter { it.stickers.isNotEmpty() }
    }
    if (shown.isEmpty()) {
        Note(
            when {
                packs == null -> "Loading"
                packs.stickers.isEmpty() -> "No sticker packs yet. Add one in Manage emoji."
                else -> "No stickers match."
            },
        )
        return
    }
    LazyVerticalGrid(GridCells.Adaptive(CellSize), Modifier.fillMaxSize()) {
        shown.forEach { pack ->
            item("title ${pack.id}", { GridItemSpan(maxLineSpan) }, "title") {
                SectionLabel(pack.name ?: "Your stickers")
            }
            items(pack.stickers, { "${pack.id} ${it.emoji.key}" }) { sticker ->
                Box(
                    Modifier
                        .aspectRatio(1f)
                        .clip(Shapes.Small)
                        .combinedClickable(
                            onLongClick = { onLongPick(sticker) },
                            onClick = { onPick(sticker) },
                        )
                        .semantics { contentDescription = sticker.body }
                        .padding(Sizes.Gap),
                ) {
                    sticker.emoji.media?.let { Emoticon(it, sticker.body, size = StickerSize) }
                }
            }
        }
    }
}
