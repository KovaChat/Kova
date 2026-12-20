package dev.alessiodam.kova.device.media

import android.content.Context
import android.media.MediaRecorder
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import dev.alessiodam.kova.core.MediaDetails
import java.io.File
import java.io.IOException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

private const val SAMPLE_RATE = 48_000
private const val BIT_RATE = 32_000
private const val LEVEL_INTERVAL_MS = 100L
private const val FULL_SCALE = 32_768f
private const val LONGEST_MS = 30 * 60 * 1000L
private const val FOLDER = "voice"

class VoiceClip(val ogg: ByteArray, val details: MediaDetails.Voice)

class VoiceRecorder private constructor(
    private val recorder: MediaRecorder,
    private val file: File,
) {
    private val handler = Handler(Looper.getMainLooper())
    private val levels = mutableListOf<Float>()
    private val length = MutableStateFlow(0L)
    private var recordedBefore = 0L
    private var resumedAt = SystemClock.elapsedRealtime()
    private var recording = true
    private val measure = object : Runnable {
        override fun run() {
            levels += recorder.maxAmplitude / FULL_SCALE
            length.value = elapsed()
            if (length.value >= LONGEST_MS) {
                pause()
            } else {
                handler.postDelayed(this, LEVEL_INTERVAL_MS)
            }
        }
    }
    val elapsedMs = length.asStateFlow()

    init {
        handler.postDelayed(measure, LEVEL_INTERVAL_MS)
    }

    fun pause() {
        if (!recording) return
        recordedBefore = elapsed()
        recording = false
        handler.removeCallbacks(measure)
        recorder.pause()
    }

    fun resume() {
        if (recording || recordedBefore >= LONGEST_MS) return
        resumedAt = SystemClock.elapsedRealtime()
        recording = true
        recorder.resume()
        handler.postDelayed(measure, LEVEL_INTERVAL_MS)
    }

    fun finish(): VoiceClip? {
        val duration = elapsed()
        val complete = close()
        val ogg = if (complete) file.readBytes() else null
        file.delete()
        if (ogg == null || ogg.isEmpty()) return null
        return VoiceClip(ogg, MediaDetails.Voice(duration.toULong(), waveform(levels)))
    }

    fun discard() {
        close()
        file.delete()
    }

    private fun elapsed() =
        recordedBefore + if (recording) SystemClock.elapsedRealtime() - resumedAt else 0

    private fun close(): Boolean {
        handler.removeCallbacks(measure)
        recording = false
        return try {
            recorder.stop()
            true
        } catch (_: RuntimeException) {
            false
        } finally {
            recorder.release()
        }
    }

    companion object {
        fun start(context: Context): VoiceRecorder? {
            val folder = File(context.cacheDir, FOLDER).apply { mkdirs() }
            val file = File.createTempFile("voice", ".ogg", folder)
            @Suppress("DEPRECATION")
            val recorder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                MediaRecorder(context)
            } else {
                MediaRecorder()
            }
            return try {
                recorder.setAudioSource(MediaRecorder.AudioSource.MIC)
                recorder.setOutputFormat(MediaRecorder.OutputFormat.OGG)
                recorder.setAudioEncoder(MediaRecorder.AudioEncoder.OPUS)
                recorder.setAudioSamplingRate(SAMPLE_RATE)
                recorder.setAudioChannels(1)
                recorder.setAudioEncodingBitRate(BIT_RATE)
                recorder.setOutputFile(file)
                recorder.prepare()
                recorder.start()
                VoiceRecorder(recorder, file)
            } catch (_: IOException) {
                recorder.release()
                file.delete()
                null
            } catch (_: RuntimeException) {
                recorder.release()
                file.delete()
                null
            }
        }
    }
}
