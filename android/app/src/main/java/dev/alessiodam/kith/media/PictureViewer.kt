package dev.alessiodam.kith.media

import android.graphics.drawable.Drawable
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.rememberTransformableState
import androidx.compose.foundation.gestures.transformable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import dev.alessiodam.kith.chat.DrawnPicture
import dev.alessiodam.kith.core.MediaRef
import dev.alessiodam.kith.picker.GifModel
import dev.alessiodam.kith.picker.gifOf
import dev.alessiodam.kith.state.LocalPictures
import dev.alessiodam.kith.state.Picture
import dev.alessiodam.kith.theme.Icons
import dev.alessiodam.kith.theme.LocalType
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Sizes
import dev.alessiodam.kith.ui.IconButton
import dev.alessiodam.kith.ui.Line
import dev.alessiodam.kith.ui.Spinner
import dev.alessiodam.kith.ui.Text
import dev.alessiodam.kith.ui.moves
import kotlin.math.abs
import kotlinx.coroutines.launch

private const val MAX_ZOOM = 8f
private const val TAP_ZOOM = 3f
private const val DETAIL = 2
private const val CLOSE_AFTER = 0.18f

@Composable
fun SlideViewer(
    gifs: GifModel,
    files: MediaFiles,
    slides: List<Shown>,
    at: Int,
    onClose: () -> Unit,
) {
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(Unit) { keyboard?.hide() }
    var bars by remember { mutableStateOf(true) }
    val scope = rememberCoroutineScope()
    val pager = rememberPagerState(at) { slides.size }
    val page = pager.currentPage
    val flight = remember(page) {
        val from = slides[page].from
        val flies = page == at && !pager.isScrollInProgress && scope.coroutineContext.moves &&
            from?.drawable != null && from.bounds != null
        Flight(from, flies)
    }
    DisposableEffect(flight) {
        scope.launch { flight.open() }
        onDispose { flight.ended() }
    }
    val close: () -> Unit = {
        if (!flight.closing) {
            scope.launch {
                flight.close()
                onClose()
            }
        }
    }
    BackHandler(onBack = close)
    Box(
        Modifier
            .fillMaxSize()
            .drawBehind { drawRect(Palette.Background, alpha = flight.share) },
    ) {
        val place = if (slides.size > 1) "${page + 1} / ${slides.size}" else null
        HorizontalPager(pager, userScrollEnabled = slides.size > 1, key = { slides[it].slide.key }) {
            val own = if (it == page) flight else remember { Flight(null, flies = false) }
            when (val slide = slides[it].slide) {
                is Slide.Picture -> Zoomable(
                    slide.image.media,
                    slides[it].from?.drawable,
                    own,
                    onTap = { bars = !bars },
                    close,
                )
                is Slide.Film -> if (it == pager.settledPage) {
                    VideoScreen(slide.video.media, slide.video.name, place, files, close)
                }
            }
        }
        val image = (slides[page].slide as? Slide.Picture)?.image
        if (bars && image != null) {
            val favorite = gifs.isFavorite(image.media.key)
            Row(
                Modifier
                    .graphicsLayer { alpha = flight.share }
                    .fillMaxWidth()
                    .background(Palette.Scrim)
                    .statusBarsPadding()
                    .padding(horizontal = Sizes.Gap / 2),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(Icons.Close, "Close", close, color = Palette.TextBright)
                CaptionView(
                    slides[page].caption,
                    Modifier
                        .weight(1f)
                        .padding(horizontal = Sizes.Gap),
                )
                place?.let { PlaceLabel(it) }
                IconButton(
                    if (favorite) Icons.Star else Icons.StarOutline,
                    if (favorite) "Remove from favorites" else "Add to favorites",
                    { gifs.toggleFavorite(gifOf(image)) },
                    color = Palette.TextBright,
                )
                IconButton(
                    Icons.Download,
                    "Save",
                    { files.use(image.media, image.name, Use.Save) },
                    color = Palette.TextBright,
                )
            }
        }
    }
}

@Composable
private fun CaptionView(caption: Caption?, modifier: Modifier) = Column(modifier) {
    caption?.let {
        Line(it.title, style = LocalType.current.strong)
        it.detail?.let { detail ->
            Line(detail, style = LocalType.current.small, color = Palette.TextSecondary)
        }
    }
}

@Composable
fun PlaceLabel(place: String) = Line(
    place,
    Modifier.padding(horizontal = Sizes.Gap),
    style = LocalType.current.label,
    color = Palette.TextBright,
)

@Composable
private fun Zoomable(
    media: MediaRef,
    preview: Drawable?,
    flight: Flight,
    onTap: () -> Unit,
    onClose: () -> Unit,
) {
    var zoom by remember(media) { mutableFloatStateOf(1f) }
    var shift by remember(media) { mutableStateOf(Offset.Zero) }
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .navigationBarsPadding(),
        contentAlignment = Alignment.Center,
    ) {
        val size = Offset(constraints.maxWidth.toFloat(), constraints.maxHeight.toFloat())
        fun limit(wanted: Offset): Offset {
            val room = size * ((zoom - 1f) / 2f)
            return Offset(wanted.x.coerceIn(-room.x, room.x), wanted.y.coerceIn(-room.y, room.y))
        }
        val gesture = rememberTransformableState { _, change, pan, _ ->
            zoom = (zoom * change).coerceIn(1f, MAX_ZOOM)
            shift = if (zoom > 1f) limit(shift + pan) else Offset(0f, shift.y + pan.y)
        }
        if (!gesture.isTransformInProgress && zoom == 1f && shift != Offset.Zero) {
            LaunchedEffect(Unit) {
                if (abs(shift.y) > size.y * CLOSE_AFTER) onClose() else shift = Offset.Zero
            }
        }
        val pictures = LocalPictures.current
        val pixels = constraints.maxWidth * DETAIL
        val picture = pictures?.get(media, false, pixels) ?: Picture.Loading
        LaunchedEffect(media, picture == Picture.Loading) {
            pictures?.load(media, false, pixels)
        }
        Box(
            Modifier
                .fillMaxSize()
                .pointerInput(media) {
                    detectTapGestures(
                        onTap = { onTap() },
                        onDoubleTap = {
                            zoom = if (zoom > 1f) 1f else TAP_ZOOM
                            shift = Offset.Zero
                        },
                    )
                }
                .transformable(gesture, { zoom > 1f || abs(it.y) > abs(it.x) }),
            contentAlignment = Alignment.Center,
        ) {
            val place = remember(flight, media) { Modifier.flying(flight, { zoom }, { shift }) }
            val shown = picture as? Picture.Ready
                ?: preview?.takeIf { picture == Picture.Loading }?.let { Picture.Ready(it) }
            shown?.drawable?.let { drawable ->
                val ratio = drawable.intrinsicWidth.toFloat() / drawable.intrinsicHeight
                DrawnPicture(shown, place.aspectRatio(ratio), still = drawable === preview)
            }
            val landed by remember(flight) { derivedStateOf { flight.share == 1f } }
            if (picture == Picture.Loading && landed) {
                Spinner()
            } else if (picture == Picture.Failed) {
                Text("Couldn't load this image.")
            }
        }
    }
}
