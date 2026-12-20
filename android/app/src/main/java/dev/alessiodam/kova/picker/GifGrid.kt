package dev.alessiodam.kova.picker

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.DrawnPicture
import dev.alessiodam.kova.core.Gif
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.state.Picture
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Choices
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.Spinner
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

private val ColumnWidth = 150.dp
private const val LOAD_AHEAD = 8
private const val SEARCH_DELAY_MS = 250L
private const val TALLEST = 0.5f
private const val WIDEST = 3f

@Composable
fun GifGrid(
    model: GifModel,
    view: GifView,
    onView: (GifView) -> Unit,
    query: String,
    onQuery: (String) -> Unit,
    onPick: (Gif) -> Unit,
    onLongPick: (Gif) -> Unit,
) {
    var tag by remember { mutableStateOf<String?>(null) }
    if (view == GifView.Klipy) {
        LaunchedEffect(query) {
            if (query.isNotBlank()) {
                delay(SEARCH_DELAY_MS)
            }
            model.search(query)
        }
    }
    val names = remember(model.library) { model.library?.tags().orEmpty() }
    val gifs by produceState(emptyList<Gif>(), view, query, tag, model.library, model.found) {
        val chosen = names.indexOf(tag).takeIf { it >= 0 }?.toUShort()
        value = withContext(Dispatchers.Default) { model.shown(view, query, chosen) }
    }
    Column(verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2)) {
        Choices(GifView.entries.map { it.label }, view.ordinal) { onView(GifView.entries[it]) }
        if (view == GifView.Klipy) {
            val words = if (query.isBlank()) {
                model.categories.map { it.name to it.query }
            } else {
                model.suggestions.map { it to it }
            }
            Chips(words.map { it.first }, null) { name ->
                words.firstOrNull { it.first == name }?.let { onQuery(it.second) }
            }
        } else {
            Chips(names, tag) { picked -> tag = picked.takeIf { it != tag } }
        }
        when {
            gifs.isNotEmpty() -> Tiles(model, view, gifs, onPick, onLongPick)
            model.loading && view == GifView.Klipy ->
                Box(Modifier.fillMaxSize(), Alignment.Center) { Spinner() }
            else -> Note(emptyText(model, view, query.isNotBlank() || tag in names))
        }
    }
}

private fun emptyText(model: GifModel, view: GifView, narrowed: Boolean) = when {
    view == GifView.Klipy -> model.error ?: "No GIFs match."
    narrowed -> "No GIFs match."
    view == GifView.Favorites -> "No favorite GIFs yet. Hold a GIF here or in a chat to add it."
    else -> "GIFs you send show up here."
}

@Composable
private fun Chips(names: List<String>, chosen: String?, onClick: (String) -> Unit) {
    if (names.isEmpty()) {
        return
    }
    Row(
        Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
    ) {
        names.forEach { name ->
            Box(
                Modifier
                    .clip(Shapes.Small)
                    .background(if (name == chosen) Palette.Selected else Palette.Field)
                    .clickable { onClick(name) }
                    .semantics { if (name == chosen) selected = true }
                    .defaultMinSize(minHeight = Sizes.Row)
                    .padding(horizontal = Sizes.FieldPadding),
                contentAlignment = Alignment.Center,
            ) {
                Line(
                    name,
                    style = LocalType.current.label,
                    color = if (name == chosen) Palette.TextBright else Palette.TextSecondary,
                )
            }
        }
    }
}

@Composable
private fun Tiles(
    model: GifModel,
    view: GifView,
    gifs: List<Gif>,
    onPick: (Gif) -> Unit,
    onLongPick: (Gif) -> Unit,
) {
    LazyVerticalStaggeredGrid(
        StaggeredGridCells.Adaptive(ColumnWidth),
        Modifier.fillMaxSize(),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        verticalItemSpacing = Sizes.Gap / 2,
    ) {
        itemsIndexed(gifs, { index, gif -> "$index ${gif.url}" }) { index, gif ->
            if (view == GifView.Klipy && index >= gifs.size - LOAD_AHEAD) {
                LaunchedEffect(gifs.size) { model.loadMore() }
            }
            Tile(model, gif, { onPick(gif) }, { onLongPick(gif) })
        }
    }
}

@Composable
private fun Tile(model: GifModel, gif: Gif, onClick: () -> Unit, onLongClick: () -> Unit) {
    val known = gif.width > 0u && gif.height > 0u
    val ratio = if (known) gif.width.toFloat() / gif.height.toFloat() else 1f
    BoxWithConstraints(
        Modifier
            .fillMaxWidth()
            .aspectRatio(ratio.coerceIn(TALLEST, WIDEST))
            .clip(Shapes.Small)
            .background(Palette.Field)
            .combinedClickable(
                onLongClickLabel = "GIF menu",
                onLongClick = onLongClick,
                onClickLabel = "Send",
                onClick = onClick,
            )
            .semantics { contentDescription = "GIF" },
    ) {
        val width = constraints.maxWidth
        val media = MediaRef(gif.src, null, false)
        when (val picture = model.previews.get(media, false, width)) {
            is Picture.Ready -> DrawnPicture(picture)
            Picture.Loading -> LaunchedEffect(gif.src) { model.load(gif, width) }
            Picture.Failed -> Glyph(Icons.Image, Modifier.align(Alignment.Center))
        }
        if (model.isFavorite(gif.url)) {
            Glyph(
                Icons.Star,
                Modifier
                    .align(Alignment.TopEnd)
                    .padding(Sizes.Gap / 2),
                Sizes.AvatarSmall,
                Palette.TextBright,
                "Favorite",
            )
        }
    }
}
