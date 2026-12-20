package dev.alessiodam.kova.state

import android.graphics.ImageDecoder
import android.graphics.drawable.Drawable
import android.util.LruCache
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.staticCompositionLocalOf
import dev.alessiodam.kova.core.MediaRef
import java.io.IOException
import java.nio.ByteBuffer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val CAPACITY_BYTES = 64 * 1024 * 1024
private const val BYTES_PER_PIXEL = 4

val LocalPictures = staticCompositionLocalOf<Pictures?> { null }
val LocalEmojiImages = staticCompositionLocalOf<Pictures?> { null }

sealed interface Picture {
    class Ready(val drawable: Drawable) : Picture
    data object Loading : Picture
    data object Failed : Picture
}

private data class Shown(val key: String, val thumbnail: Boolean, val width: Int)

@Stable
class Pictures(
    private val scope: CoroutineScope,
    private val request: (MediaRef, Boolean) -> Unit,
) {
    private val ready = object : LruCache<Shown, Drawable>(CAPACITY_BYTES) {
        override fun sizeOf(key: Shown, value: Drawable) =
            value.intrinsicWidth * value.intrinsicHeight * BYTES_PER_PIXEL
    }
    private val wanted = HashMap<Pair<String, Boolean>, MutableSet<Int>>()
    private val failed = HashSet<Pair<String, Boolean>>()
    private val changes = mutableIntStateOf(0)

    fun get(media: MediaRef, thumbnail: Boolean, width: Int): Picture {
        changes.intValue
        return ready[Shown(media.key, thumbnail, width)]?.let { Picture.Ready(it) }
            ?: if (media.key to thumbnail in failed) Picture.Failed else Picture.Loading
    }

    fun load(media: MediaRef, thumbnail: Boolean, width: Int) {
        val key = media.key to thumbnail
        if (media.hidden || ready[Shown(media.key, thumbnail, width)] != null || key in failed) {
            return
        }
        val waiting = wanted[key]
        if (waiting == null) {
            wanted[key] = mutableSetOf(width)
            request(media, thumbnail)
        } else {
            waiting.add(width)
        }
    }

    fun retry(media: MediaRef, thumbnail: Boolean, width: Int) {
        failed.remove(media.key to thumbnail)
        load(media, thumbnail, width)
        changes.intValue += 1
    }

    fun finished(key: String, thumbnail: Boolean, bytes: ByteArray?) {
        val entry = key to thumbnail
        val widths = wanted.remove(entry) ?: return
        scope.launch {
            widths.forEach { width ->
                val picture = bytes?.let { withContext(Dispatchers.Default) { decode(it, width) } }
                if (picture == null) {
                    failed.add(entry)
                } else {
                    ready.put(Shown(key, thumbnail, width), picture)
                }
            }
            changes.intValue += 1
        }
    }

    fun forgetFailed() {
        if (failed.isNotEmpty()) {
            failed.clear()
            changes.intValue += 1
        }
    }
}

fun decode(bytes: ByteArray, width: Int): Drawable? = try {
    val source = ImageDecoder.createSource(ByteBuffer.wrap(bytes))
    ImageDecoder.decodeDrawable(source) { decoder, info, _ ->
        val scale = width.toFloat() / info.size.width
        if (scale < 1f) {
            decoder.setTargetSize(width, (info.size.height * scale).toInt().coerceAtLeast(1))
        }
    }
} catch (_: IOException) {
    null
}
