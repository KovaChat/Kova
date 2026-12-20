package dev.alessiodam.kova.device.calls

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.PixelFormat
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import android.widget.FrameLayout
import dev.alessiodam.kova.core.nextPicture
import dev.alessiodam.kova.device.Native
import java.nio.ByteBuffer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val BYTES_PER_PIXEL = 4

@SuppressLint("ViewConstructor")
class VideoView(context: Context, private val feedId: String, mirrored: Boolean) :
    FrameLayout(context), SurfaceHolder.Callback {
    private val picture = SurfaceView(context)
    private var scope: CoroutineScope? = null
    private var painting: Job? = null
    private var pictureWidth = 0
    private var pictureHeight = 0

    init {
        addView(picture, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0))
        picture.holder.setFormat(PixelFormat.RGBX_8888)
        picture.holder.addCallback(this)
        if (mirrored) picture.scaleX = -1f
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    }

    override fun onDetachedFromWindow() {
        scope?.cancel()
        scope = null
        super.onDetachedFromWindow()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val height = MeasureSpec.getSize(heightMeasureSpec)
        setMeasuredDimension(width, height)
        val (shownWidth, shownHeight) = fitted(width, height)
        picture.measure(
            MeasureSpec.makeMeasureSpec(shownWidth, MeasureSpec.EXACTLY),
            MeasureSpec.makeMeasureSpec(shownHeight, MeasureSpec.EXACTLY),
        )
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        val x = (right - left - picture.measuredWidth) / 2
        val y = (bottom - top - picture.measuredHeight) / 2
        picture.layout(x, y, x + picture.measuredWidth, y + picture.measuredHeight)
    }

    private fun fitted(width: Int, height: Int): Pair<Int, Int> {
        if (pictureWidth == 0 || pictureHeight == 0) return width to height
        val scale = minOf(width / pictureWidth.toFloat(), height / pictureHeight.toFloat())
        return (pictureWidth * scale).toInt() to (pictureHeight * scale).toInt()
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        painting = scope?.launch(Dispatchers.Default) { paint(holder.surface) }
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        painting?.cancel()
    }

    private suspend fun paint(surface: Surface) {
        var pixels = ByteArray(0)
        var bitmap = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)
        while (true) {
            val size = nextPicture(feedId, width.toUInt(), height.toUInt()) ?: return
            val (pictureWidth, pictureHeight) = size.width.toInt() to size.height.toInt()
            if (bitmap.width != pictureWidth || bitmap.height != pictureHeight) {
                pixels = ByteArray(pictureWidth * pictureHeight * BYTES_PER_PIXEL)
                bitmap = Bitmap.createBitmap(pictureWidth, pictureHeight, Bitmap.Config.ARGB_8888)
                bitmap.setHasAlpha(false)
                withContext(Dispatchers.Main) { resize(pictureWidth, pictureHeight) }
            }
            if (!Native.picture(feedId, pixels)) continue
            bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(pixels))
            currentCoroutineContext().ensureActive()
            draw(surface, bitmap)
        }
    }

    private fun resize(width: Int, height: Int) {
        pictureWidth = width
        pictureHeight = height
        picture.holder.setFixedSize(width, height)
        requestLayout()
    }
}

private fun draw(surface: Surface, bitmap: Bitmap) {
    val canvas = try {
        surface.lockCanvas(null)
    } catch (_: IllegalArgumentException) {
        return
    } catch (_: IllegalStateException) {
        return
    } ?: return
    canvas.scale(canvas.width / bitmap.width.toFloat(), canvas.height / bitmap.height.toFloat())
    canvas.drawBitmap(bitmap, 0f, 0f, null)
    surface.unlockCanvasAndPost(canvas)
}
