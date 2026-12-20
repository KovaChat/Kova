package dev.alessiodam.kova.chat

import androidx.compose.runtime.Immutable
import androidx.compose.ui.geometry.Rect
import dev.alessiodam.kova.core.AlbumPart
import dev.alessiodam.kova.core.GalleryItem
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.media.Slide

const val MOST_TILES = 5
const val TILE_GAP = 4f
private const val ROW_SHAPE = 0.75f

@Immutable
sealed interface Album {
    data class Head(val members: List<ChatRow.Text>) : Album
    data object Part : Album
}

fun joinAlbums(rows: MutableList<ChatRow>) {
    var index = 0
    while (index < rows.size) {
        val places = albumFrom(rows, index)
        if (places.size > 1) {
            join(rows, places)
        }
        index = (places.lastOrNull() ?: index) + 1
    }
}

private fun join(rows: MutableList<ChatRow>, places: List<Int>) {
    val members = places.map { (rows[it] as ChatRow.Text).copy(album = null) }
    places.forEachIndexed { number, place ->
        val album = when {
            places.size == 1 -> null
            number == 0 -> Album.Head(members)
            else -> Album.Part
        }
        rows[place] = members[number].copy(album = album)
    }
}

fun splitAlbums(rows: MutableList<ChatRow>, endsAfter: Set<String>) {
    var members = ArrayList<Int>()
    rows.toList().forEachIndexed { index, row ->
        val album = (row as? ChatRow.Text)?.album
        if (album is Album.Head) {
            members = ArrayList()
        }
        if (album != null) {
            members += index
            join(rows, members)
        }
        if (row.key in endsAfter) {
            members = ArrayList()
        }
    }
}

private fun albumFrom(rows: List<ChatRow>, first: Int): List<Int> {
    val places = ArrayList<Int>()
    val sender = (rows[first] as? ChatRow.Text)?.message?.senderId
    for (index in first..rows.lastIndex) {
        val message = (rows[index] as? ChatRow.Text)?.message ?: break
        val part = message.album
        if (part == null && places.isNotEmpty() && !message.replyable && message.senderId == sender) {
            continue
        }
        if (part == null || (part == AlbumPart.FIRST) != places.isEmpty()) {
            break
        }
        places += index
        if (part == AlbumPart.LAST) {
            break
        }
    }
    return places
}

fun slideOf(message: Message): Slide? = when (val body = message.body) {
    is MessageBody.Image -> Slide.Picture(message.id.value, body.value)
    is MessageBody.Video -> Slide.Film(message.id.value, body.value)
    else -> null
}

fun slidesOf(message: Message, items: List<GalleryItem>): List<Slide> =
    items.mapIndexedNotNull { index, item ->
        val key = "${message.id.value} $index"
        when (item) {
            is GalleryItem.Image -> Slide.Picture(key, item.value)
            is GalleryItem.Video -> Slide.Film(key, item.value)
            is GalleryItem.Audio, is GalleryItem.File -> null
        }
    }

// The size only depends on the number of pictures, so nothing moves while they load.
fun tilePlaces(count: Int, width: Float): List<Rect> {
    val half = (width - TILE_GAP) / 2
    fun line(top: Float, columns: Int, height: Float) = List(columns) { column ->
        val wide = (width - TILE_GAP * (columns - 1)) / columns
        val left = (wide + TILE_GAP) * column
        Rect(left, top, left + wide, top + height)
    }
    return when (count) {
        0 -> emptyList()
        1 -> line(0f, 1, width * ROW_SHAPE)
        2 -> line(0f, 2, half)
        3 -> {
            val big = (width - TILE_GAP) * 2 / 3
            val small = (big - TILE_GAP) / 2
            listOf(
                Rect(0f, 0f, big, big),
                Rect(big + TILE_GAP, 0f, width, small),
                Rect(big + TILE_GAP, small + TILE_GAP, width, big),
            )
        }
        4 -> line(0f, 2, half * ROW_SHAPE) + line(half * ROW_SHAPE + TILE_GAP, 2, half * ROW_SHAPE)
        else -> line(0f, 2, half * ROW_SHAPE) +
            line(half * ROW_SHAPE + TILE_GAP, 3, (width - 2 * TILE_GAP) / 3)
    }
}
