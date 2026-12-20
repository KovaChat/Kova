package dev.alessiodam.kova

import dev.alessiodam.kova.device.crashedThread
import dev.alessiodam.kova.device.mainThread
import java.io.ByteArrayOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private class Proto {
    private val out = ByteArrayOutputStream()

    fun number(field: Int, value: Long) = apply {
        varint(field * 8L)
        varint(value)
    }

    fun bytes(field: Int, value: ByteArray) = apply {
        varint(field * 8L + 2)
        varint(value.size.toLong())
        out.write(value)
    }

    fun text(field: Int, value: String) = bytes(field, value.encodeToByteArray())

    fun message(field: Int, value: Proto) = bytes(field, value.done())

    fun done(): ByteArray = out.toByteArray()

    private fun varint(value: Long) {
        var rest = value
        while (rest and 0x7fL.inv() != 0L) {
            out.write((rest and 0x7f or 0x80).toInt())
            rest = rest ushr 7
        }
        out.write(rest.toInt())
    }
}

class TracesTest {
    private fun frame(function: String, file: String, offset: Long) =
        Proto().number(1, offset).text(4, function).text(6, file)

    private fun thread(id: Long, vararg frames: Proto): Proto {
        val thread = Proto().number(1, id).text(2, "secret thread")
        frames.forEach { thread.message(4, it) }
        thread.message(5, Proto().text(1, "secret memory"))
        return Proto().number(1, id).message(2, thread)
    }

    private fun tombstone(vararg crashed: Proto) = Proto()
        .text(2, "secret fingerprint")
        .number(6, 7)
        .message(10, Proto().number(1, 11).text(2, "SIGSEGV"))
        .text(14, "secret abort @kay:example.org")
        .message(16, thread(5, frame("other", "/system/lib64/libc.so", 1)))
        .message(16, thread(7, *crashed))
        .done()

    @Test
    fun aNativeCrashKeepsOnlyFunctionsAndLibraryOffsets() {
        val trace = crashedThread(
            tombstone(
                frame("abort", "/apex/secret/libc.so", 16),
                frame("", "/data/app/~~secret==/base.apk!libkova.so", 0xabcL),
                frame("/data/secret", "/data/user/0/secret.db", 1),
            ),
        )
        assertEquals("SIGSEGV", trace.signal)
        assertEquals(listOf("abort", "libkova.so + 0xabc", "unknown + 0x1"), trace.frames)
    }

    @Test
    fun aFreezeKeepsOnlyTheMainThread() {
        val trace = mainThread(
            """
            Subject: Input dispatching timed out (secret window)
            Cmd line: dev.alessiodam.kova
            "Worker" prio=5 tid=2 Native
              at secret.Worker.run(Worker.java:1)

            "main" prio=5 tid=1 Blocked
              | group="secret" sCount=1
              native: #00 pc 00000000000ab1  /apex/secret/libc.so (__epoll_pwait+8) (BuildId: 12)
              native: #00 pc 0004d31a  [anon:secret] (offset 2000000) (android.os.Binder.transact +10)
              native: #01 pc 0000000000000f  /data/app/secret/lib/libkova.so (???)
              at android.os.MessageQueue.next(MessageQueue.java:335)
              - waiting to lock <0x1> (a secret.Lock) held by thread 9
              at dev.alessiodam.kova.Rooms${'$'}load${'$'}1.invoke(Rooms.kt:4)

            "Later" prio=5
              at secret.Later.run(Later.java:1)
            """.trimIndent(),
        )
        assertEquals(
            listOf(
                "__epoll_pwait",
                "android.os.Binder.transact",
                "libkova.so + 0xf",
                "android.os.MessageQueue.next",
                "dev.alessiodam.kova.Rooms${'$'}load${'$'}1.invoke",
            ),
            trace.frames,
        )
    }

    @Test
    fun cutOffAndDamagedTracesNeverShowTheirContent() {
        val whole = tombstone(frame("abort", "/apex/secret/libc.so", 16))
        (0..whole.size).forEach { length ->
            val trace = try {
                crashedThread(whole.copyOf(length))
            } catch (_: IllegalArgumentException) {
                null
            }
            assertTrue(trace == null || trace.frames.all { it == "abort" })
        }
        assertNull(crashedThread(ByteArray(0)).signal)
        assertTrue(mainThread("secret\nnothing here").frames.isEmpty())
    }
}
