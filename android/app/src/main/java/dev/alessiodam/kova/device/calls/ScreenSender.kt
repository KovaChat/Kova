package dev.alessiodam.kova.device.calls

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.Image
import android.media.ImageReader
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.util.DisplayMetrics
import android.util.Size
import android.view.Display
import dev.alessiodam.kova.device.Native
import kotlin.math.max
import kotlin.math.min

private const val NAME = "screen"
private const val WAITING_IMAGES = 3
private const val FRAME_MS = 33L
private const val SHORT_SIDE = 720

class ScreenSender(context: Context, private val ended: () -> Unit) {
    private val projections = context.getSystemService(MediaProjectionManager::class.java)
    private val displays = context.getSystemService(DisplayManager::class.java)
    private val sound = ScreenSound()
    private var consent: Intent? = null
    private var withSound = false
    private var projection: MediaProjection? = null
    private var thread: HandlerThread? = null
    private var copy: VirtualDisplay? = null
    private var reader: ImageReader? = null
    private var size = Size(0, 0)
    private var newest: Image? = null
    private var sending = false
    private var sentAt = 0L
    private var packed = ByteArray(0)

    private val turned = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(displayId: Int) = Unit

        override fun onDisplayRemoved(displayId: Int) = Unit

        override fun onDisplayChanged(displayId: Int) {
            if (displayId == Display.DEFAULT_DISPLAY) {
                metrics().let { resize(it.widthPixels, it.heightPixels) }
            }
        }
    }

    private val watcher = object : MediaProjection.Callback() {
        override fun onStop() = ended()

        override fun onCapturedContentResize(width: Int, height: Int) = resize(width, height)
    }

    fun allow(consent: Intent, withSound: Boolean) {
        this.consent = consent
        this.withSound = withSound
    }

    fun start() {
        val allowed = consent ?: return
        consent = null
        val projection = try {
            projections.getMediaProjection(Activity.RESULT_OK, allowed)
        } catch (_: SecurityException) {
            null
        } ?: return ended()
        val thread = HandlerThread(NAME).also { it.start() }
        val handler = Handler(thread.looper)
        this.projection = projection
        this.thread = thread
        handler.post { mirror(projection, handler) }
        if (withSound) sound.start(projection)
    }

    private fun mirror(projection: MediaProjection, handler: Handler) {
        projection.registerCallback(watcher, handler)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            displays.registerDisplayListener(turned, handler)
        }
        val screen = metrics()
        size = sharedSize(screen.widthPixels, screen.heightPixels)
        val reader = reader(size, handler)
        this.reader = reader
        try {
            copy = projection.createVirtualDisplay(
                NAME,
                size.width,
                size.height,
                screen.densityDpi,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                reader.surface,
                null,
                handler,
            )
        } catch (_: SecurityException) {
            ended()
        } catch (_: IllegalStateException) {
            ended()
        }
    }

    fun stop() {
        consent = null
        sound.stop()
        thread?.quitSafely()
        thread?.join()
        thread = null
        displays.unregisterDisplayListener(turned)
        projection?.unregisterCallback(watcher)
        copy?.release()
        copy = null
        projection?.stop()
        projection = null
        forgetImages()
        packed = ByteArray(0)
    }

    private fun reader(size: Size, handler: Handler): ImageReader {
        val reader = ImageReader.newInstance(
            size.width,
            size.height,
            PixelFormat.RGBA_8888,
            WAITING_IMAGES,
        )
        reader.setOnImageAvailableListener({ ready ->
            val image = ready.acquireLatestImage() ?: return@setOnImageAvailableListener
            newest?.close()
            newest = image
            if (!sending) {
                sending = true
                handler.postAtTime(::send, max(sentAt + FRAME_MS, SystemClock.uptimeMillis()))
            }
        }, handler)
        return reader
    }

    private fun send() {
        sending = false
        val image = newest ?: return
        newest = null
        sentAt = SystemClock.uptimeMillis()
        image.use {
            val needed = pixelsSize(it.width, it.height)
            if (packed.size != needed) packed = ByteArray(needed)
            packPixels(it, packed)
            Native.screenFrame(packed, it.width, it.height)
        }
    }

    private fun resize(width: Int, height: Int) {
        val wanted = sharedSize(width, height)
        val copy = copy ?: return
        val thread = thread ?: return
        if (wanted == size) return
        size = wanted
        val next = reader(wanted, Handler(thread.looper))
        copy.surface = next.surface
        copy.resize(wanted.width, wanted.height, metrics().densityDpi)
        forgetImages()
        reader = next
    }

    private fun forgetImages() {
        newest?.close()
        newest = null
        sending = false
        reader?.close()
        reader = null
    }

    @Suppress("DEPRECATION")
    private fun metrics() = DisplayMetrics().also {
        displays.getDisplay(Display.DEFAULT_DISPLAY).getRealMetrics(it)
    }
}

fun sharedSize(width: Int, height: Int): Size {
    val (sharedWidth, sharedHeight) = sharedSides(width, height)
    return Size(sharedWidth, sharedHeight)
}

fun sharedSides(width: Int, height: Int): Pair<Int, Int> {
    val scale = min(1f, SHORT_SIDE.toFloat() / min(width, height).coerceAtLeast(1))
    val even = { side: Int -> max(2, (side * scale).toInt() and 1.inv()) }
    return even(width) to even(height)
}
