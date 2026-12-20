package dev.alessiodam.kith.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kith.chat.text.RichTextView
import dev.alessiodam.kith.core.GalleryItem
import dev.alessiodam.kith.core.MediaVisibility
import dev.alessiodam.kith.core.MessageBody
import dev.alessiodam.kith.core.MessageId
import dev.alessiodam.kith.core.SendState
import dev.alessiodam.kith.media.Shown
import dev.alessiodam.kith.media.Slide
import dev.alessiodam.kith.media.Thumbnail
import dev.alessiodam.kith.media.rememberThumbnail
import dev.alessiodam.kith.theme.Icons
import dev.alessiodam.kith.theme.LocalType
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Shapes
import dev.alessiodam.kith.theme.Sizes
import dev.alessiodam.kith.ui.Button
import dev.alessiodam.kith.ui.Glyph
import dev.alessiodam.kith.ui.Line
import dev.alessiodam.kith.ui.Text

private const val MORE_SHADE = 0.6f
private val Inset = 6.dp
private val PlaySize = 40.dp
private val MarkLine = 2.dp

private class Tile(val row: ChatRow.Text, val slide: Slide) {
    val hidden get() = row.message.media == MediaVisibility.HIDDEN
}

class TileFinder {
    var row: LayoutCoordinates? = null
    val tiles = HashMap<MessageId, LayoutCoordinates>()

    fun at(place: Offset): MessageId? {
        val row = row?.takeIf { it.isAttached } ?: return null
        return tiles.entries.firstOrNull { (_, tile) ->
            tile.isAttached && row.localBoundingBoxOf(tile).contains(place)
        }?.key
    }
}

@Composable
fun AlbumContent(
    members: List<ChatRow.Text>,
    revealed: Map<String, Set<Int>>,
    mark: Mark?,
    finder: TileFinder,
) {
    val actions = LocalChatActions.current
    Grid(members.mapNotNull { row -> slideOf(row.message)?.let { Tile(row, it) } }, mark, finder)
    val hidden = members.filter { it.message.media == MediaVisibility.HIDDEN }
    if (hidden.isNotEmpty()) {
        ShowAll { hidden.forEach { actions.showMedia(it.message.id, true) } }
    }
    val numbered = members.count { it.text != null } > 1
    members.forEachIndexed { index, row ->
        val text = row.text ?: return@forEachIndexed
        WithMenu(row) {
            Row(
                Modifier.padding(top = Sizes.Gap / 2),
                horizontalArrangement = Arrangement.spacedBy(Inset),
            ) {
                if (numbered) Line("${index + 1}.", color = Palette.Muted)
                RichTextView(text, revealed[row.key].orEmpty(), LocalType.current.body)
            }
        }
    }
}

@Composable
fun GalleryContent(row: ChatRow.Text, gallery: MessageBody.Gallery) {
    val actions = LocalChatActions.current
    val items = gallery.value.items
    val tiles = slidesOf(row.message, items).map { Tile(row, it) }
    Grid(tiles, null, null)
    if (tiles.any { it.hidden }) {
        ShowAll { actions.showMedia(row.message.id, true) }
    }
    items.forEach { item ->
        when (item) {
            is GalleryItem.Audio -> AudioCard(item.value, actions.files)
            is GalleryItem.File -> FileCard(item.value)
            is GalleryItem.Image, is GalleryItem.Video -> Unit
        }
    }
}

@Composable
fun WithMenu(row: ChatRow.Text, content: @Composable () -> Unit) {
    val actions = LocalChatActions.current
    CompositionLocalProvider(LocalMessageMenu provides { actions.openMenu(row) }, content)
}

@Composable
private fun ShowAll(onShow: () -> Unit) =
    Button("Show all", onShow, Modifier.padding(top = Sizes.Gap / 2))

@Composable
private fun Grid(tiles: List<Tile>, mark: Mark?, finder: TileFinder?) {
    if (tiles.isEmpty()) {
        return
    }
    val actions = LocalChatActions.current
    val thumbnails = tiles.map { rememberThumbnail(it.slide.key) }
    val shown = tiles.zip(thumbnails).filter { (tile, _) -> !tile.hidden }
        .map { (tile, thumbnail) -> Shown(tile.slide, thumbnail, captionOf(tile.row)) }
    BoxWithConstraints(Modifier.padding(top = Sizes.Gap / 2)) {
        val width = minOf(maxWidth, MaxWidth)
        val places = tilePlaces(minOf(tiles.size, MOST_TILES), width.value)
        Box(
            Modifier
                .size(width, places.maxOf { it.bottom }.dp)
                .clip(Shapes.Small),
        ) {
            places.forEachIndexed { index, place ->
                val tile = tiles[index]
                val more = if (index == places.lastIndex) tiles.size - places.size else 0
                val marked = mark?.takeIf { mark ->
                    mark.key == tile.row.key || more > 0 && tiles.drop(index).any { it.row.key == mark.key }
                }
                WithMenu(tile.row) {
                    Box(
                        Modifier
                            .offset(place.left.dp, place.top.dp)
                            .size(place.width.dp, place.height.dp)
                            .clipToBounds()
                            .onPlaced { finder?.tiles?.set(tile.row.message.id, it) },
                    ) {
                        TileView(tile, "${index + 1} of ${tiles.size}", place.width / place.height, thumbnails[index], more) {
                            actions.openSlides(shown, shown.indexOfFirst { it.slide === tile.slide })
                        }
                        Marks(tile, more, marked)
                    }
                }
            }
        }
    }
}

@Composable
private fun TileView(
    tile: Tile,
    place: String,
    ratio: Float,
    thumbnail: Thumbnail,
    more: Int,
    onOpen: () -> Unit,
) = BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
    val actions = LocalChatActions.current
    val slide = tile.slide
    val word = if (slide is Slide.Picture) "Picture" else "Video"
    val name = when (slide) {
        is Slide.Picture -> slide.image.name
        is Slide.Film -> slide.video.name
    }
    val label = "$word $place, ${plainOf(tile.row.message).ifEmpty { name }}"
    val media = when (slide) {
        is Slide.Picture -> slide.image.media
        is Slide.Film -> slide.video.poster
    }
    if (tile.hidden) {
        HiddenTile(slide, "Show ${word.lowercase()}", label, more > 0) { actions.showMedia(tile.row.message.id, true) }
    } else if (media == null) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Palette.Surface)
                .messageTap("Open", onTap = onOpen)
                .semantics { contentDescription = label },
        )
    } else {
        val (image, size) = when (slide) {
            is Slide.Picture -> slide.image to (slide.image.width to slide.image.height)
            is Slide.Film -> null to (slide.video.width to slide.video.height)
        }
        val shape = fit(size.first, size.second, maxWidth).second
        RemotePicture(
            media,
            thumbnail = image?.animated != true,
            maxWidth,
            ratio,
            label,
            onOpen,
            image?.blurhash,
            thumbnail,
            covers = maxOf(1f, shape / ratio),
        )
    }
    if (slide is Slide.Film && !tile.hidden) {
        PlayMark(PlaySize)
    }
}

@Composable
private fun HiddenTile(slide: Slide, action: String, label: String, bare: Boolean, onShow: () -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .background(Palette.Field)
            .messageTap(action, onTap = onShow)
            .semantics(mergeDescendants = true) { contentDescription = label },
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (!bare) {
            Glyph(if (slide is Slide.Picture) Icons.Image else Icons.Video, color = Palette.Muted)
            Line(action, style = LocalType.current.small)
        }
    }
}

@Composable
private fun Marks(tile: Tile, more: Int, mark: Mark?) = Box(Modifier.fillMaxSize()) {
    val message = tile.row.message
    if (more > 0) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Palette.Background.copy(alpha = MORE_SHADE)),
            contentAlignment = Alignment.Center,
        ) { Text("+$more", style = LocalType.current.title) }
    }
    if (message.state == SendState.FAILED) {
        Glyph(
            Icons.AlertCircle,
            Modifier
                .padding(Inset)
                .background(Palette.Background, Shapes.Small),
            color = Palette.Error,
            label = "Couldn't send",
        )
    }
    if (message.reactions.isNotEmpty() && message.body !is MessageBody.Gallery) {
        Box(
            Modifier
                .align(Alignment.BottomStart)
                .padding(Inset),
        ) { Reactions(message) }
    }
    mark?.let {
        Box(
            Modifier
                .fillMaxSize()
                .border(MarkLine, Palette.Accent.copy(alpha = it.strength)),
        )
    }
}
