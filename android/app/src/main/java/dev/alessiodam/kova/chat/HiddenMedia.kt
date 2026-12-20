package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.Image
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.Video
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line

private val MinWidth = 180.dp

fun mediaWord(message: Message): String = when (val body = message.body) {
    is MessageBody.Image -> wordOf(body.value)
    is MessageBody.Video -> "video"
    else -> "pictures"
}

private fun wordOf(image: Image) = if (image.sticker) "sticker" else "picture"

@Composable
fun HiddenPicture(image: Image, onShow: () -> Unit) {
    val limit = if (image.sticker) StickerSide else MaxHeight
    val details = listOf(image.name, sizeLabel(image.size))
    HiddenMedia(Icons.Image, wordOf(image), details, image.width to image.height, limit, onShow)
}

@Composable
fun HiddenVideo(video: Video, onShow: () -> Unit) {
    val details = listOf(video.name, sizeLabel(video.size))
    HiddenMedia(Icons.Video, "video", details, video.width to video.height, MaxHeight, onShow)
}

@Composable
private fun HiddenMedia(
    icon: Icon,
    word: String,
    details: List<String>,
    size: Pair<UInt?, UInt?>,
    limit: Dp,
    onShow: () -> Unit,
) = BoxWithConstraints(Modifier.padding(top = Sizes.Gap / 2)) {
    val (width, ratio) = fit(size.first, size.second, minOf(maxWidth, MaxWidth), limit)
    Column(
        Modifier
            .width(width.coerceAtLeast(MinWidth))
            .background(Palette.Field, Shapes.Small)
            .defaultMinSize(minHeight = width / ratio)
            .padding(Sizes.FieldPadding),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Glyph(icon, color = Palette.Muted)
            Line(word.replaceFirstChar(Char::uppercase), color = Palette.Muted)
        }
        Line(details.filter { it.isNotEmpty() }.joinToString(", "), style = LocalType.current.small)
        Button("Show $word", onShow)
    }
}
