package dev.alessiodam.kova.device.calls

import android.annotation.SuppressLint
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.media.projection.MediaProjection
import android.os.Process
import dev.alessiodam.kova.core.screenSound
import kotlin.concurrent.thread

private const val SAMPLE_RATE = 48_000
private const val BYTES_PER_FRAME = 4
private const val CHUNK_BYTES = SAMPLE_RATE / 50 * BYTES_PER_FRAME
private const val BUFFERED_CHUNKS = 4
private val SharedUsages = listOf(
    AudioAttributes.USAGE_MEDIA,
    AudioAttributes.USAGE_GAME,
    AudioAttributes.USAGE_UNKNOWN,
)

class ScreenSound {
    @Volatile
    private var running = false
    private var recording: Thread? = null

    fun start(projection: MediaProjection) {
        val recorder = open(projection) ?: return
        running = true
        recording = thread(name = "screen-sound") { record(recorder) }
    }

    fun stop() {
        running = false
        recording?.join()
        recording = null
    }

    private fun record(recorder: AudioRecord) {
        Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO)
        val samples = ByteArray(CHUNK_BYTES)
        try {
            recorder.startRecording()
            while (running) {
                if (recorder.read(samples, 0, samples.size) != samples.size) break
                screenSound(samples)
            }
        } catch (_: IllegalStateException) {
            return
        } finally {
            recorder.release()
        }
    }

    @SuppressLint("MissingPermission")
    private fun open(projection: MediaProjection): AudioRecord? {
        val shared = AudioPlaybackCaptureConfiguration.Builder(projection)
        SharedUsages.forEach(shared::addMatchingUsage)
        val format = AudioFormat.Builder()
            .setSampleRate(SAMPLE_RATE)
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
            .setChannelMask(AudioFormat.CHANNEL_IN_STEREO)
            .build()
        return try {
            AudioRecord.Builder()
                .setAudioFormat(format)
                .setBufferSizeInBytes(BUFFERED_CHUNKS * CHUNK_BYTES)
                .setAudioPlaybackCaptureConfig(shared.build())
                .build()
        } catch (_: SecurityException) {
            null
        } catch (_: UnsupportedOperationException) {
            null
        }
    }
}
