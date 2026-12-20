package dev.alessiodam.kova.device.calls

import android.Manifest.permission.RECORD_AUDIO
import android.content.Context
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTimestamp
import android.media.AudioTrack
import android.media.MediaRecorder
import android.os.Process
import dev.alessiodam.kova.core.nextSound
import dev.alessiodam.kova.core.recorded
import kotlin.concurrent.thread

private const val SAMPLE_RATE = 48_000
private const val CHUNK_FRAMES = SAMPLE_RATE / 100
private const val BYTES_PER_SAMPLE = 2
private const val SPEAKER_CHANNELS = 2
private const val BUFFERED_CHUNKS = 4
private const val NANOS_PER_MS = 1_000_000L
private const val MAX_LATENCY_MS = 500L

class CallSound(private val context: Context) {
    @Volatile
    private var running = false
    private var speaker: Thread? = null
    private var microphone: Thread? = null

    @Synchronized
    fun start() {
        if (!running) {
            running = true
            speaker = thread(name = "speaker") { play() }
        }
        val allowed = context.checkSelfPermission(RECORD_AUDIO) == PERMISSION_GRANTED
        if (microphone == null && allowed) {
            microphone = thread(name = "microphone") { record() }
        }
    }

    @Synchronized
    fun stop() {
        running = false
        speaker?.join()
        microphone?.join()
        speaker = null
        microphone = null
    }

    private fun play() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        val format = AudioFormat.Builder()
            .setSampleRate(SAMPLE_RATE)
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
            .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
            .build()
        val attributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
            .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
            .build()
        val smallest = AudioTrack.getMinBufferSize(
            SAMPLE_RATE,
            AudioFormat.CHANNEL_OUT_STEREO,
            AudioFormat.ENCODING_PCM_16BIT,
        )
        val buffered = BUFFERED_CHUNKS * CHUNK_FRAMES * SPEAKER_CHANNELS * BYTES_PER_SAMPLE
        val track = AudioTrack.Builder()
            .setAudioAttributes(attributes)
            .setAudioFormat(format)
            .setBufferSizeInBytes(maxOf(smallest, buffered))
            .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
            .build()
        val timestamp = AudioTimestamp()
        var written = 0L
        try {
            track.play()
            while (running) {
                val played = track.getTimestamp(timestamp)
                val latency = if (played) waiting(written, timestamp) else 0L
                val samples = nextSound(latency.toUInt())
                if (track.write(samples, 0, samples.size) < 0) break
                written += CHUNK_FRAMES
            }
        } finally {
            track.release()
        }
    }

    private fun waiting(written: Long, timestamp: AudioTimestamp): Long {
        val age = (System.nanoTime() - timestamp.nanoTime) / NANOS_PER_MS
        val queued = (written - timestamp.framePosition) * 1000 / SAMPLE_RATE
        return (queued - age).coerceIn(0, MAX_LATENCY_MS)
    }

    private fun record() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        val recorder = openRecorder() ?: return
        val samples = ByteArray(CHUNK_FRAMES * BYTES_PER_SAMPLE)
        val timestamp = AudioTimestamp()
        var read = 0L
        try {
            recorder.startRecording()
            while (running) {
                if (recorder.read(samples, 0, samples.size) != samples.size) break
                read += CHUNK_FRAMES
                val known = recorder.getTimestamp(timestamp, AudioTimestamp.TIMEBASE_MONOTONIC)
                val latency = if (known == AudioRecord.SUCCESS) age(read, timestamp) else 0L
                recorded(samples, latency.toUInt())
            }
        } finally {
            recorder.release()
        }
    }

    private fun age(read: Long, timestamp: AudioTimestamp): Long {
        val behind = (timestamp.framePosition - read) * 1000 / SAMPLE_RATE
        val since = (System.nanoTime() - timestamp.nanoTime) / NANOS_PER_MS
        return (behind + since).coerceIn(0, MAX_LATENCY_MS)
    }

    private fun openRecorder(): AudioRecord? {
        val channel = AudioFormat.CHANNEL_IN_MONO
        val encoding = AudioFormat.ENCODING_PCM_16BIT
        val smallest = AudioRecord.getMinBufferSize(SAMPLE_RATE, channel, encoding)
        val size = maxOf(smallest, BUFFERED_CHUNKS * CHUNK_FRAMES * BYTES_PER_SAMPLE)
        val source = MediaRecorder.AudioSource.VOICE_COMMUNICATION
        val recorder = try {
            AudioRecord(source, SAMPLE_RATE, channel, encoding, size)
        } catch (_: SecurityException) {
            return null
        }
        if (recorder.state == AudioRecord.STATE_INITIALIZED) return recorder
        recorder.release()
        return null
    }
}
