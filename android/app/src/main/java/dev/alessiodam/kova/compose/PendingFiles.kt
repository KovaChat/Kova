package dev.alessiodam.kova.compose

import android.content.Context
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import dev.alessiodam.kova.core.MediaDetails
import dev.alessiodam.kova.core.PersonalData
import dev.alessiodam.kova.core.PickedFile
import dev.alessiodam.kova.core.UploadSource
import dev.alessiodam.kova.core.VideoThumbnail
import dev.alessiodam.kova.device.media.safeName
import dev.alessiodam.kova.state.decodeSmall
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.net.URLConnection
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

const val UPLOADS = "uploads"
private const val PREVIEW_SIZE = 160
private const val THUMBNAIL_WIDTH = 800
private const val THUMBNAIL_HEIGHT = 600
private const val JPEG_QUALITY = 80
private const val TURNED = 180

data class Pending(
    val id: Long,
    val name: String,
    val size: ULong? = null,
    val preview: ImageBitmap? = null,
    val file: File? = null,
    val details: MediaDetails? = null,
    val personal: PersonalData? = null,
)

@Stable
class PendingFiles(
    private val context: Context,
    private val scope: CoroutineScope,
    private val onError: (String) -> Unit,
) {
    val files = mutableStateListOf<Pending>()
    val ready get() = files.all { it.file != null }
    val personal get() = personalFiles(files.map { it.personal })
    private var next = System.nanoTime()

    fun add(addresses: List<Uri>) = addresses.forEach(::add)

    private fun add(address: Uri) {
        val id = next++
        files.add(Pending(id, "Reading the file"))
        scope.launch {
            val read = withContext(Dispatchers.IO) { read(id, address) }
                ?.let { found -> found.copy(personal = found.file?.let { examine(it) }) }
            val index = files.indexOfFirst { it.id == id }
            when {
                index < 0 -> read?.file?.delete()
                read != null -> files[index] = read
                else -> {
                    files.removeAt(index)
                    onError("Couldn't read that file.")
                }
            }
        }
    }

    fun remove(pending: Pending) {
        files.remove(pending)
        pending.file?.delete()
    }

    fun take(): List<PickedFile> {
        val taken = files.mapNotNull { pending ->
            pending.file?.let { PickedFile(UploadSource.Path(it.path), pending.details) }
        }
        files.clear()
        return taken
    }

    private fun read(id: Long, address: Uri): Pending? = try {
        val file = copyTo(context, id, address)
        val type = context.contentResolver.getType(address)
            ?: URLConnection.guessContentTypeFromName(file.name).orEmpty()
        val video = if (type.startsWith("video/")) probe(file) else null
        val preview = video?.second
            ?: if (type.startsWith("image/")) decodeSmall(file, PREVIEW_SIZE) else null
        Pending(id, file.name, file.length().toULong(), preview, file, video?.first)
    } catch (_: IOException) {
        null
    } catch (_: SecurityException) {
        null
    }

    companion object {
        fun clear(context: Context) {
            File(context.cacheDir, UPLOADS).deleteRecursively()
        }
    }
}

private fun probe(file: File): Pair<MediaDetails, ImageBitmap?>? {
    val reader = MediaMetadataRetriever()
    return try {
        reader.setDataSource(file.path)
        val number = { key: Int -> reader.extractMetadata(key)?.toUIntOrNull() ?: 0u }
        val width = number(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH)
        val height = number(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)
        val turn = number(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION).toInt()
        val length = number(MediaMetadataRetriever.METADATA_KEY_DURATION).toULong()
        val frame = reader.getScaledFrameAtTime(
            0,
            MediaMetadataRetriever.OPTION_CLOSEST_SYNC,
            THUMBNAIL_WIDTH,
            THUMBNAIL_HEIGHT,
        )
        val upright = turn % TURNED == 0
        MediaDetails.Video(
            if (upright) width else height,
            if (upright) height else width,
            length,
            frame?.let(::thumbnail),
        ) to frame?.asImageBitmap()
    } catch (_: RuntimeException) {
        null
    } finally {
        reader.release()
    }
}

private fun thumbnail(frame: Bitmap): VideoThumbnail {
    val bytes = ByteArrayOutputStream()
    frame.compress(Bitmap.CompressFormat.JPEG, JPEG_QUALITY, bytes)
    return VideoThumbnail(bytes.toByteArray(), frame.width.toUInt(), frame.height.toUInt())
}

suspend fun copyForUpload(context: Context, address: Uri): String? = withContext(Dispatchers.IO) {
    try {
        copyTo(context, System.nanoTime(), address).path
    } catch (_: IOException) {
        null
    } catch (_: SecurityException) {
        null
    }
}

fun uploadFolder(context: Context, id: Long = System.nanoTime()): File =
    File(context.cacheDir, "$UPLOADS/$id").apply { mkdirs() }

private fun copyTo(context: Context, id: Long, address: Uri): File {
    val folder = uploadFolder(context, id)
    try {
        val file = File(folder, safeName(nameOf(context, address)))
        val input = context.contentResolver.openInputStream(address) ?: throw IOException("no input")
        input.use { source -> file.outputStream().use { source.copyTo(it) } }
        return file
    } catch (problem: IOException) {
        folder.deleteRecursively()
        throw problem
    }
}

suspend fun sizeOf(context: Context, address: Uri): Long = withContext(Dispatchers.IO) {
    try {
        context.contentResolver.openAssetFileDescriptor(address, "r")?.use { it.length } ?: 0
    } catch (_: IOException) {
        0
    } catch (_: SecurityException) {
        0
    }
}

fun nameOf(context: Context, address: Uri): String {
    val columns = arrayOf(OpenableColumns.DISPLAY_NAME)
    val shown = context.contentResolver.query(address, columns, null, null, null)
        ?.use { if (it.moveToFirst()) it.getString(0) else null }
    return shown ?: address.lastPathSegment ?: "file"
}
