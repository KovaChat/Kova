package dev.alessiodam.kova.picker

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.text.Emoticon
import dev.alessiodam.kova.core.Emoji
import dev.alessiodam.kova.core.EmojiCategory
import dev.alessiodam.kova.core.EmojiIndex
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.fixedSize
import dev.alessiodam.kova.ui.withColorCross
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val CellSize = 44.dp
private val GlyphSize = 26.dp
private const val SEARCH_LIMIT = 90u

@Composable
fun EmojiGrid(
    model: EmojiModel,
    query: String,
    onPick: (Emoji) -> Unit,
    onLongPick: (Emoji) -> Unit,
) {
    val settings = model.settings
    val packs = model.packs
    val sections by produceState<List<EmojiSection>?>(null, settings, packs, query) {
        value = withContext(Dispatchers.Default) {
            if (query.isBlank()) {
                emojiSections(settings, packs)
            } else {
                val index = EmojiIndex(
                    packs?.packs.orEmpty(),
                    settings.favorites,
                    settings.skinTone,
                )
                val found = index.use { it.search(query.trim(), SEARCH_LIMIT) }
                listOf(drawable(EmojiSection("Results", found, null))).filter { it.emoji.isNotEmpty() }
            }
        }
    }
    val shown = sections
    when {
        shown == null -> Box(Modifier.fillMaxSize(), Alignment.Center) { Spinner() }
        shown.isEmpty() -> Note("No emoji match.")
        else -> Sections(shown, onPick, onLongPick)
    }
}

@Composable
private fun Sections(
    sections: List<EmojiSection>,
    onPick: (Emoji) -> Unit,
    onLongPick: (Emoji) -> Unit,
) {
    val grid = rememberLazyGridState()
    val scope = rememberCoroutineScope()
    val starts = remember(sections) {
        sections.runningFold(0) { start, section -> start + section.emoji.size + 1 }
    }
    val current by remember(starts) {
        derivedStateOf { starts.indexOfLast { it <= grid.firstVisibleItemIndex } }
    }
    Column {
        LazyVerticalGrid(
            GridCells.Adaptive(CellSize),
            Modifier
                .weight(1f)
                .fillMaxWidth(),
            grid,
        ) {
            sections.forEachIndexed { index, section ->
                item("title $index", { GridItemSpan(maxLineSpan) }, "title") {
                    SectionLabel(section.title)
                }
                items(section.emoji, { "$index ${it.key}" }, contentType = { "emoji" }) {
                    EmojiCell(it, GlyphSize, { onPick(it) }, { onLongPick(it) })
                }
            }
        }
        if (sections.size > 1) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
            ) {
                sections.forEachIndexed { index, section ->
                    IconButton(
                        iconOf(section),
                        section.title,
                        { scope.launch { grid.scrollToItem(starts[index]) } },
                        selected = index == current,
                    )
                }
            }
        }
    }
}

@Composable
fun EmojiCell(emoji: Emoji, size: Dp, onClick: () -> Unit, onLongClick: (() -> Unit)? = null) {
    Box(
        Modifier
            .aspectRatio(1f)
            .clip(Shapes.Small)
            .combinedClickable(onLongClick = onLongClick, onClick = onClick)
            .semantics { contentDescription = emoji.shortcode ?: emoji.key }
            .padding(Sizes.Gap / 2),
        contentAlignment = Alignment.Center,
    ) {
        val media = emoji.media
        if (media == null) {
            BasicText(
                emoji.key.withColorCross(),
                style = LocalType.current.body.copy(fontSize = fixedSize(size)),
                softWrap = false,
            )
        } else {
            Emoticon(media, emoji.shortcode ?: "emoji")
        }
    }
}

private fun iconOf(section: EmojiSection): Icon = when (section.category) {
    EmojiCategory.SMILEYS -> Icons.Emoji
    EmojiCategory.PEOPLE -> Icons.Account
    EmojiCategory.NATURE -> Icons.Paw
    EmojiCategory.FOOD -> Icons.Food
    EmojiCategory.TRAVEL -> Icons.Car
    EmojiCategory.ACTIVITIES -> Icons.Soccer
    EmojiCategory.OBJECTS -> Icons.Lightbulb
    EmojiCategory.SYMBOLS -> Icons.Heart
    EmojiCategory.FLAGS -> Icons.Flag
    null -> when (section.title) {
        "Favorites" -> Icons.Star
        "Recently used" -> Icons.Clock
        else -> Icons.Package
    }
}
