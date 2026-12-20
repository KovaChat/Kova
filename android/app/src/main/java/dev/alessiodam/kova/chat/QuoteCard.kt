package dev.alessiodam.kova.chat

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RadialGradient
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.net.Uri
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.toArgb
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.theme.Palette
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val WIDTH = 1280
private const val HEIGHT = 720
private const val PORTRAIT = 520
private const val PORTRAIT_X = 40
private const val TEXT_X = 630f
private const val TEXT_WIDTH = 560
private const val LONGEST = 600
private const val MOST_LINES = 7
private const val LINE_HEIGHT = 1.15f
private const val NAME_SIZE = 28f
private const val NAME_GAP = 48f
private const val HANDLE_SIZE = 20f
private const val HANDLE_GAP = 12f
private const val BRIGHTNESS = 0.86f
private const val FADE_START = 0.56f
private const val FILE_NAME = "quote.png"
private val QuoteSizes = listOf(40f, 32f, 26f)

suspend fun drawQuote(
    context: Context,
    message: Message,
    name: String,
    text: String,
    portrait: ImageBitmap?,
): Uri = withContext(Dispatchers.Default) {
    val picture = Bitmap.createBitmap(WIDTH, HEIGHT, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(picture)
    canvas.drawColor(Palette.Background.toArgb())
    val software = portrait?.asAndroidBitmap()?.copy(Bitmap.Config.ARGB_8888, false)
    drawPortrait(canvas, software, message.senderId)
    drawWords(context, canvas, text, name, message.senderId)
    val folder = File(context.cacheDir, "quotes").apply { mkdirs() }
    val file = File(folder, FILE_NAME)
    file.outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
    Uri.fromFile(file)
}

private fun drawPortrait(canvas: Canvas, portrait: Bitmap?, userId: String) {
    val top = (HEIGHT - PORTRAIT) / 2
    val place = RectF(
        PORTRAIT_X.toFloat(),
        top.toFloat(),
        (PORTRAIT_X + PORTRAIT).toFloat(),
        (top + PORTRAIT).toFloat(),
    )
    if (portrait == null) {
        canvas.drawRect(place, Paint().apply { color = Palette.sender(userId).toArgb() })
        return
    }
    val side = minOf(portrait.width, portrait.height)
    val left = (portrait.width - side) / 2
    val upper = (portrait.height - side) / 2
    val gray = ColorMatrix().apply {
        setSaturation(0f)
        postConcat(ColorMatrix().apply { setScale(BRIGHTNESS, BRIGHTNESS, BRIGHTNESS, 1f) })
    }
    val layer = canvas.saveLayer(place, null)
    canvas.drawBitmap(
        portrait,
        Rect(left, upper, left + side, upper + side),
        place,
        Paint(Paint.FILTER_BITMAP_FLAG).apply { colorFilter = ColorMatrixColorFilter(gray) },
    )
    val fade = RadialGradient(
        place.centerX(),
        place.centerY(),
        PORTRAIT / 2f,
        intArrayOf(android.graphics.Color.BLACK, android.graphics.Color.BLACK, 0),
        floatArrayOf(0f, FADE_START, 1f),
        Shader.TileMode.CLAMP,
    )
    canvas.drawRect(
        place,
        Paint().apply {
            shader = fade
            xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN)
        },
    )
    canvas.restoreToCount(layer)
}

private fun drawWords(
    context: Context,
    canvas: Canvas,
    text: String,
    name: String,
    userId: String,
) {
    val assets = context.assets
    val plain = Typeface.createFromAsset(assets, "IBMPlexSans-Regular.ttf")
    val strong = Typeface.createFromAsset(assets, "IBMPlexSans-SemiBold.ttf")
    val short = if (text.length > LONGEST) text.take(LONGEST).trimEnd() + "…" else text
    val layouts = QuoteSizes.asSequence().map { size ->
        layout("“$short”", paint(plain, size, Palette.Text.toArgb()), Int.MAX_VALUE)
    }
    val quote = layouts.firstOrNull { it.lineCount <= MOST_LINES } ?: layout(
        "“$short”",
        paint(plain, QuoteSizes.last(), Palette.Text.toArgb()),
        MOST_LINES,
    )
    val sender = layout(name, paint(strong, NAME_SIZE, Palette.TextBright.toArgb()), 1)
    val handle = layout(userId, paint(plain, HANDLE_SIZE, Palette.Muted.toArgb()), 1)
    val total = quote.height + NAME_GAP + sender.height + HANDLE_GAP + handle.height
    canvas.translate(TEXT_X, (HEIGHT - total) / 2)
    quote.draw(canvas)
    canvas.translate(0f, quote.height + NAME_GAP)
    sender.draw(canvas)
    canvas.translate(0f, sender.height + HANDLE_GAP)
    handle.draw(canvas)
}

private fun paint(face: Typeface, size: Float, ink: Int) = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
    typeface = face
    textSize = size
    color = ink
}

private fun layout(text: String, paint: TextPaint, lines: Int): StaticLayout =
    StaticLayout.Builder.obtain(text, 0, text.length, paint, TEXT_WIDTH)
        .setAlignment(Layout.Alignment.ALIGN_CENTER)
        .setLineSpacing(0f, LINE_HEIGHT)
        .setMaxLines(lines)
        .setEllipsize(TextUtils.TruncateAt.END)
        .build()
