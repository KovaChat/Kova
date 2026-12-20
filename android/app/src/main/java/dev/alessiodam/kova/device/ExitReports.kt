package dev.alessiodam.kova.device

import android.app.ActivityManager
import android.app.ActivityManager.RunningAppProcessInfo.IMPORTANCE_CACHED
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build
import androidx.annotation.RequiresApi
import dev.alessiodam.kova.BuildConfig
import dev.alessiodam.kova.core.reportCrash
import dev.alessiodam.kova.state.Preferences
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream

private const val MOST_EXITS = 16
private const val MOST_BYTES = 2 * 1024 * 1024
private const val BUFFER_BYTES = 64 * 1024

fun reportExits(context: Context, preferences: Preferences) {
    val allowed = !BuildConfig.DEBUG && preferences.crashReports == true
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R || !allowed) {
        return
    }
    val exits = context.getSystemService(ActivityManager::class.java)
        .getHistoricalProcessExitReasons(null, 0, MOST_EXITS)
        .filter { it.timestamp > preferences.exitsSeenAt }
    exits.maxOfOrNull { it.timestamp }?.let(preferences::exitsSeen)
    exits.sortedBy { it.timestamp }.forEach { exit ->
        describe(exit)?.let { (kind, frames) -> reportCrash(kind, "", frames) }
    }
}

@RequiresApi(Build.VERSION_CODES.R)
private fun describe(exit: ApplicationExitInfo): CrashPlace? = when (exit.reason) {
    ApplicationExitInfo.REASON_CRASH_NATIVE -> {
        val trace = traceOf(exit, ::crashedThread)
        CrashPlace(
            listOfNotNull("native crash", trace?.signal).joinToString(" "),
            trace?.frames.orEmpty(),
        )
    }
    ApplicationExitInfo.REASON_ANR -> CrashPlace(
        "freeze",
        traceOf(exit) { mainThread(it.decodeToString()) }?.frames.orEmpty(),
    )
    ApplicationExitInfo.REASON_LOW_MEMORY ->
        CrashPlace("killed for memory", emptyList()).takeIf { exit.importance < IMPORTANCE_CACHED }
    else -> null
}

@RequiresApi(Build.VERSION_CODES.R)
private fun traceOf(exit: ApplicationExitInfo, parse: (ByteArray) -> Trace): Trace? = try {
    exit.traceInputStream?.use { parse(firstBytes(it)) }
} catch (_: IOException) {
    null
} catch (_: IllegalArgumentException) {
    null
}

private fun firstBytes(source: InputStream): ByteArray {
    val bytes = ByteArrayOutputStream()
    val buffer = ByteArray(BUFFER_BYTES)
    while (bytes.size() < MOST_BYTES) {
        val read = source.read(buffer, 0, minOf(buffer.size, MOST_BYTES - bytes.size()))
        if (read < 0) break
        bytes.write(buffer, 0, read)
    }
    return bytes.toByteArray()
}
