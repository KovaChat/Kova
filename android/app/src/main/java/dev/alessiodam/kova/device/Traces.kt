package dev.alessiodam.kova.device

private const val UNKNOWN = "unknown"
private const val THREAD_ID = 6
private const val SIGNAL = 10
private const val THREADS = 16
private const val SIGNAL_NAME = 2
private const val MAP_KEY = 1
private const val MAP_VALUE = 2
private const val BACKTRACE = 4
private const val OFFSET = 1
private const val FUNCTION = 4
private const val FILE = 6
private const val VARINT_BITS = 7
private const val LONGEST_VARINT = 70
private const val MAIN_THREAD = "\"main\" "
private val SignalName = Regex("SIG[A-Z0-9]+")
private val Function = Regex("""[\w.$:~<>(),*&\[\] +-]+""")
private val Library = Regex("""[\w.+-]+\.(so|apk|odex|oat|dex|jar)""")
private val JavaFrame = Regex("""\s*at ([\w.$<>-]+)\(.*""")
private val NativeFrame =
    Regex("""\s*native: #\d+ pc ([0-9a-f]+)\s+(\S+)(?: \(offset \w+\))?(?: \((.+?) ?\+\d+\).*)?.*""")

class Trace(val signal: String?, val frames: List<String>)

fun crashedThread(tombstone: ByteArray): Trace {
    var thread = 0L
    var signal: String? = null
    val threads = HashMap<Long, Proto>()
    Proto(tombstone, 0, tombstone.size).read { field, number, content ->
        when (field) {
            THREAD_ID -> thread = number
            SIGNAL -> signal = content.texts(SIGNAL_NAME).firstOrNull(SignalName::matches)
            THREADS -> {
                var id = 0L
                content.read { part, key, value ->
                    when (part) {
                        MAP_KEY -> id = key
                        MAP_VALUE -> threads[id] = value
                    }
                }
            }
        }
    }
    val frames = mutableListOf<String>()
    threads[thread]?.read { field, _, frame -> if (field == BACKTRACE) frames += frameOf(frame) }
    return Trace(signal, frames)
}

fun mainThread(freeze: String): Trace {
    val lines = freeze.lineSequence()
        .dropWhile { !it.startsWith(MAIN_THREAD) }
        .drop(1)
        .takeWhile { it.isNotBlank() }
    return Trace(
        null,
        lines.mapNotNull { line ->
            JavaFrame.matchEntire(line)?.let { it.groupValues[1] }
                ?: NativeFrame.matchEntire(line)?.let { found ->
                    val (offset, path, function) = found.destructured
                    frame(function, path, offset.toULongOrNull(radix = 16) ?: 0uL)
                }
        }.toList(),
    )
}

private fun frameOf(message: Proto): String {
    var offset = 0L
    message.read { field, number, _ -> if (field == OFFSET) offset = number }
    val function = message.texts(FUNCTION).firstOrNull().orEmpty()
    return frame(function, message.texts(FILE).firstOrNull().orEmpty(), offset.toULong())
}

private fun frame(function: String, path: String, offset: ULong): String {
    if (Function.matches(function)) {
        return function
    }
    val library = path.substringAfterLast('/').substringAfterLast('!').takeIf(Library::matches)
    return "${library ?: UNKNOWN} + 0x${offset.toString(radix = 16)}"
}

private class Proto(val bytes: ByteArray, val start: Int, val end: Int) {
    fun texts(wanted: Int): List<String> = buildList {
        read { field, _, content ->
            if (field == wanted) add(bytes.decodeToString(content.start, content.end))
        }
    }

    fun read(onField: (field: Int, number: Long, content: Proto) -> Unit) {
        var at = start
        val next = {
            var value = 0L
            var shift = 0
            do {
                require(at < end && shift < LONGEST_VARINT) { "broken number" }
                val byte = bytes[at++].toInt()
                value = value or ((byte and 0x7f).toLong() shl shift)
                shift += VARINT_BITS
            } while (byte < 0)
            value
        }
        val empty = Proto(bytes, start, start)
        while (at < end) {
            val tag = next()
            val field = (tag ushr 3).toInt()
            when ((tag and 7).toInt()) {
                0 -> onField(field, next(), empty)
                1 -> at += Long.SIZE_BYTES
                2 -> {
                    val length = next()
                    if (length !in 0..end - at) {
                        return
                    }
                    val from = at
                    at += length.toInt()
                    onField(field, 0, Proto(bytes, from, at))
                }
                5 -> at += Int.SIZE_BYTES
                else -> return
            }
        }
    }
}
