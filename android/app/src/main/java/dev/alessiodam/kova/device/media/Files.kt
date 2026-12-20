package dev.alessiodam.kova.device.media

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import android.provider.MediaStore.MediaColumns
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val FALLBACK_TYPE = "application/octet-stream"
private const val FOLDER = "Kova"
private const val SHARED = "shared"
private const val LONGEST_NAME = 120

fun mimeType(name: String): String = MimeTypeMap.getSingleton()
    .getMimeTypeFromExtension(File(name).extension.lowercase())
    ?: FALLBACK_TYPE

suspend fun saveForUser(context: Context, file: File, name: String): Uri? =
    withContext(Dispatchers.IO) {
        val type = mimeType(name)
        val (collection, folder) = place(type)
        val values = ContentValues().apply {
            put(MediaColumns.DISPLAY_NAME, safeName(name))
            put(MediaColumns.MIME_TYPE, type)
            put(MediaColumns.RELATIVE_PATH, "$folder/$FOLDER")
            put(MediaColumns.IS_PENDING, 1)
        }
        val resolver = context.contentResolver
        val target = resolver.insert(collection, values) ?: return@withContext null
        try {
            val output = resolver.openOutputStream(target) ?: throw IOException("no output")
            output.use { to -> file.inputStream().use { it.copyTo(to) } }
            val done = ContentValues().apply { put(MediaColumns.IS_PENDING, 0) }
            target.takeIf { resolver.update(it, done, null, null) == 1 }
        } catch (_: IOException) {
            resolver.delete(target, null, null)
            null
        }
    }

suspend fun share(context: Context, file: File, name: String): Boolean {
    val address = offer(context, file, name) ?: return false
    val intent = Intent(Intent.ACTION_SEND)
        .setType(mimeType(name))
        .putExtra(Intent.EXTRA_STREAM, address)
    return start(context, Intent.createChooser(readable(intent, address), null))
}

suspend fun forgetShared(context: Context) = withContext(Dispatchers.IO) {
    File(context.cacheDir, SHARED).deleteRecursively()
}

suspend fun openElsewhere(context: Context, file: File, name: String): Boolean {
    val address = offer(context, file, name) ?: return false
    return openSaved(context, address, name)
}

suspend fun isThere(context: Context, address: Uri): Boolean = withContext(Dispatchers.IO) {
    try {
        context.contentResolver.openFileDescriptor(address, "r")?.use { true } == true
    } catch (_: IOException) {
        false
    } catch (_: SecurityException) {
        false
    }
}

fun openSaved(context: Context, address: Uri, name: String): Boolean {
    val intent = Intent(Intent.ACTION_VIEW).setDataAndType(address, mimeType(name))
    return start(context, readable(intent, address))
}

private fun place(type: String): Pair<Uri, String> {
    val volume = MediaStore.VOLUME_EXTERNAL_PRIMARY
    return when (type.substringBefore('/')) {
        "image" -> MediaStore.Images.Media.getContentUri(volume) to Environment.DIRECTORY_PICTURES
        "video" -> MediaStore.Video.Media.getContentUri(volume) to Environment.DIRECTORY_MOVIES
        "audio" -> MediaStore.Audio.Media.getContentUri(volume) to Environment.DIRECTORY_MUSIC
        else -> MediaStore.Downloads.getContentUri(volume) to Environment.DIRECTORY_DOWNLOADS
    }
}

private suspend fun offer(context: Context, file: File, name: String): Uri? =
    withContext(Dispatchers.IO) {
        try {
            val folder = File(context.cacheDir, SHARED).apply { mkdirs() }
            val copy = file.copyTo(File(folder, safeName(name)), overwrite = true)
            FileProvider.getUriForFile(context, "${context.packageName}.files", copy)
        } catch (_: IOException) {
            null
        }
    }

private fun readable(intent: Intent, address: Uri): Intent {
    intent.clipData = ClipData.newRawUri(null, address)
    return intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
}

private fun start(context: Context, intent: Intent): Boolean = try {
    context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    true
} catch (_: ActivityNotFoundException) {
    false
}

fun safeName(name: String): String {
    val kept = name.map { if (it in "/\\:*?\"<>|" || it.isISOControl()) '_' else it }
    return kept.joinToString("").trim().trimStart('.').takeLast(LONGEST_NAME).ifEmpty { "file" }
}
