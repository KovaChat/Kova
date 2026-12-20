package dev.alessiodam.kova.device

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Rect
import android.media.Image
import android.os.SystemClock
import android.util.Size
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import dev.alessiodam.kova.core.decodeQrCode
import dev.alessiodam.kova.device.calls.Camera
import dev.alessiodam.kova.device.calls.brightness

private const val PAUSE_BETWEEN_TRIES_MS = 150L
private val ScanSize = Size(1280, 720)

@SuppressLint("ViewConstructor")
class CodeScanner(
    context: Context,
    private val found: (code: ByteArray) -> Unit,
    failed: () -> Unit,
) : ViewGroup(context), SurfaceHolder.Callback {
    private val preview = SurfaceView(context)
    private val camera = Camera(context, { image, _ -> read(image) }) { post(failed) }
    private var tried = 0L
    private var done = false

    init {
        clipChildren = true
        addView(preview)
        preview.holder.setFixedSize(ScanSize.width, ScanSize.height)
        preview.holder.addCallback(this)
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val height = MeasureSpec.getSize(heightMeasureSpec)
        setMeasuredDimension(width, height)
        val upright = context.resources.configuration.run { screenHeightDp >= screenWidthDp }
        val shape = if (upright) Size(ScanSize.height, ScanSize.width) else ScanSize
        val scale = maxOf(width / shape.width.toFloat(), height / shape.height.toFloat())
        preview.measure(
            MeasureSpec.makeMeasureSpec((shape.width * scale).toInt(), MeasureSpec.EXACTLY),
            MeasureSpec.makeMeasureSpec((shape.height * scale).toInt(), MeasureSpec.EXACTLY),
        )
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        val x = (right - left - preview.measuredWidth) / 2
        val y = (bottom - top - preview.measuredHeight) / 2
        preview.layout(x, y, x + preview.measuredWidth, y + preview.measuredHeight)
        preview.clipBounds = Rect(-x, -y, right - left - x, bottom - top - y)
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        camera.start(false, ScanSize, holder.surface)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit

    override fun surfaceDestroyed(holder: SurfaceHolder) = camera.stop()

    private fun read(image: Image) {
        val now = SystemClock.elapsedRealtime()
        if (done || now - tried < PAUSE_BETWEEN_TRIES_MS) return
        val size = image.width.toUInt() to image.height.toUInt()
        val code = decodeQrCode(brightness(image), size.first, size.second)
        tried = SystemClock.elapsedRealtime()
        if (code != null) {
            done = true
            post { found(code) }
        }
    }
}
