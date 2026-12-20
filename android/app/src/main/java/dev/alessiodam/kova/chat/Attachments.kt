package dev.alessiodam.kova.chat

import android.graphics.Bitmap
import android.graphics.Rect
import android.graphics.drawable.AnimatedImageDrawable
import android.graphics.drawable.Drawable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.Image
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.Video
import dev.alessiodam.kova.core.decodeBlurhash
import dev.alessiodam.kova.media.Caption
import dev.alessiodam.kova.media.Shown
import dev.alessiodam.kova.media.Slide
import dev.alessiodam.kova.media.Thumbnail
import dev.alessiodam.kova.media.flownFrom
import dev.alessiodam.kova.media.rememberThumbnail
import dev.alessiodam.kova.state.LocalPictures
import dev.alessiodam.kova.state.LocalPreferences
import dev.alessiodam.kova.state.Picture
import dev.alessiodam.kova.state.shownName
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Text
import java.nio.ByteBuffer

internal val MaxWidth = 400.dp
internal val MaxHeight = 320.dp
private val MinSide = 48.dp
internal val StickerSide = 180.dp
private val FallbackWidth = 280.dp
private const val FALLBACK_RATIO = 4f / 3f
private val SmallestText = 160.dp
private val PlaySize = 56.dp

enum class Filling { Stretched, Whole, Covering }
private const val BLUR_SIZE = 32

fun fit(width: UInt?, height: UInt?, maxWidth: Dp, maxHeight: Dp = MaxHeight): Pair<Dp, Float> {
    if (width == null || height == null || width == 0u || height == 0u) {
        return minOf(FallbackWidth, maxWidth) to FALLBACK_RATIO
    }
    val ratio = (width.toFloat() / height.toFloat())
        .coerceIn(MinSide / maxHeight, maxWidth / MinSide)
    val byHeight = maxHeight * ratio
    val natural = width.toInt().coerceAtMost(maxWidth.value.toInt()).dp
    return minOf(maxWidth, byHeight, natural).coerceAtLeast(minOf(MinSide, byHeight)) to ratio
}

@Composable
fun captionOf(row: ChatRow.Text) =
    Caption(shownName(row.message.senderId, row.message.senderName), row.time)

@Composable
fun PictureAttachment(image: Image, caption: Caption) {
    val actions = LocalChatActions.current
    BoxWithConstraints(Modifier.padding(top = Sizes.Gap / 2)) {
        val limit = if (image.sticker) StickerSide else MaxHeight
        val (width, ratio) = fit(image.width, image.height, minOf(maxWidth, MaxWidth), limit)
        val thumbnail = rememberThumbnail(image.media.key)
        RemotePicture(
            image.media,
            thumbnail = !image.animated,
            width,
            ratio,
            if (image.sticker) "Sticker, ${image.name}" else "Image, ${image.name}",
            {
                val slide = Slide.Picture(image.media.key, image)
                if (!image.sticker) actions.openSlides(listOf(Shown(slide, thumbnail, caption)), 0)
            },
            image.blurhash,
            thumbnail,
        )
    }
}

@Composable
fun RemotePicture(
    media: MediaRef,
    thumbnail: Boolean,
    width: Dp,
    ratio: Float,
    label: String,
    onClick: () -> Unit,
    blurhash: String? = null,
    flies: Thumbnail? = null,
    covers: Float? = null,
) {
    val pictures = LocalPictures.current
    val pixels = with(LocalDensity.current) { (width * (covers ?: 1f)).roundToPx() }
    val picture = pictures?.get(media, thumbnail, pixels) ?: Picture.Loading
    if (picture == Picture.Loading) {
        LaunchedEffect(media, pixels) { pictures?.load(media, thumbnail, pixels) }
    }
    flies?.drawable = (picture as? Picture.Ready)?.drawable
    val failed = picture == Picture.Failed
    Box(
        Modifier
            .width(width)
            .aspectRatio(ratio)
            .then(flies?.let { Modifier.flownFrom(it) } ?: Modifier)
            .clip(Shapes.Small)
            .background(if (picture is Picture.Ready) Palette.Background else Palette.Field)
            .messageTap(if (failed) "Try again" else "Open") {
                if (failed) pictures?.retry(media, thumbnail, pixels) else onClick()
            }
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        when (picture) {
            is Picture.Ready ->
                DrawnPicture(picture, filling = if (covers == null) Filling.Stretched else Filling.Covering)
            Picture.Loading -> blurhash?.let { Blur(it) }
            Picture.Failed -> if (width < SmallestText) {
                Glyph(Icons.AlertCircle, color = Palette.Muted)
            } else Text(
                "Couldn't load this image. Tap to try again.",
                Modifier.padding(Sizes.Gap),
                style = LocalType.current.label,
            )
        }
    }
}

@Composable
private fun Blur(hash: String) {
    val blur = remember(hash) {
        decodeBlurhash(hash, BLUR_SIZE.toUInt(), BLUR_SIZE.toUInt())?.let { pixels ->
            Bitmap.createBitmap(BLUR_SIZE, BLUR_SIZE, Bitmap.Config.ARGB_8888)
                .apply { copyPixelsFromBuffer(ByteBuffer.wrap(pixels)) }
                .asImageBitmap()
        }
    } ?: return
    androidx.compose.foundation.Image(
        blur,
        null,
        Modifier.fillMaxSize(),
        contentScale = ContentScale.FillBounds,
    )
}

@Composable
fun DrawnPicture(
    picture: Picture.Ready,
    modifier: Modifier = Modifier,
    filling: Filling = Filling.Stretched,
    still: Boolean = false,
) {
    val drawable = picture.drawable
    var frame by remember(drawable) { mutableIntStateOf(0) }
    val animates = LocalPreferences.current?.now?.animateGifs != false
    if (drawable is AnimatedImageDrawable && animates && !still) {
        DisposableEffect(drawable) {
            drawable.callback = FrameCallback { frame += 1 }
            drawable.start()
            onDispose {
                drawable.stop()
                drawable.callback = null
            }
        }
    }
    Box(
        modifier
            .fillMaxSize()
            .drawBehind {
                frame
                drawable.bounds = boundsOf(drawable, size, filling)
                drawIntoCanvas { drawable.draw(it.nativeCanvas) }
            },
    )
}

private fun boundsOf(drawable: Drawable, size: Size, filling: Filling): Rect {
    val width = size.width.toInt()
    val height = size.height.toInt()
    if (filling == Filling.Stretched || drawable.intrinsicWidth <= 0 || drawable.intrinsicHeight <= 0) {
        return Rect(0, 0, width, height)
    }
    val across = size.width / drawable.intrinsicWidth
    val down = size.height / drawable.intrinsicHeight
    val scale = if (filling == Filling.Whole) minOf(across, down) else maxOf(across, down)
    val left = (width - drawable.intrinsicWidth * scale).toInt() / 2
    val top = (height - drawable.intrinsicHeight * scale).toInt() / 2
    return Rect(left, top, width - left, height - top)
}

@Composable
fun PlayMark(size: Dp, modifier: Modifier = Modifier) {
    Box(
        modifier
            .size(size)
            .background(Palette.Scrim, Shapes.Panel),
        contentAlignment = Alignment.Center,
    ) {
        Glyph(Icons.Play, color = Palette.TextBright)
    }
}

@Composable
fun VideoAttachment(video: Video) {
    val actions = LocalChatActions.current
    BoxWithConstraints(Modifier.padding(top = Sizes.Gap / 2)) {
        val (width, ratio) = fit(video.width, video.height, minOf(maxWidth, MaxWidth))
        val open = { actions.openSlides(listOf(Shown(Slide.Film(video.media.key, video))), 0) }
        val label = "Video, ${video.name}"
        val poster = video.poster
        if (poster == null) {
            Box(
                Modifier
                    .width(width)
                    .aspectRatio(ratio)
                    .background(Palette.Surface, Shapes.Small)
                    .messageTap("Play", onTap = open)
                    .semantics { contentDescription = label },
            )
        } else {
            RemotePicture(poster, true, width, ratio, label, open)
        }
        PlayMark(PlaySize, Modifier.align(Alignment.Center))
        video.durationMs?.let {
            Line(
                durationLabel(it),
                Modifier
                    .align(Alignment.BottomEnd)
                    .padding(Sizes.Gap)
                    .background(Palette.Background, Shapes.Small)
                    .padding(horizontal = Sizes.Gap / 2),
                style = LocalType.current.small,
                color = Palette.Text,
            )
        }
    }
}
