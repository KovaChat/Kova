package dev.alessiodam.kova.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.state.LocalAvatars
import dev.alessiodam.kova.state.LocalPreferences
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes

private val PresenceSize = 12.dp
private val PresenceBorder = 2.dp
private val PresenceOffset = 3.dp
private val TagSize = 14.dp
private const val TAG_LETTERS = 2
private const val CIRCLE_EDGE = 0.146f

@Composable
fun fixedSize(size: Dp): TextUnit = with(LocalDensity.current) { size.toSp() }

@Composable
fun avatarShape(): Shape =
    if (LocalPreferences.current?.now?.roundAvatars == true) CircleShape else Shapes.Avatar

@Composable
fun Avatar(
    seed: String,
    media: MediaRef?,
    size: Dp,
    modifier: Modifier = Modifier,
    shape: Shape = avatarShape(),
    presence: Color? = null,
    around: Color = Palette.Background,
) {
    val picture = avatarPicture(media, size)
    Box(modifier.size(size)) {
        Picture(picture, Palette.sender(seed), shape, size)
        presence?.let {
            val offset = if (shape == CircleShape) PresenceSize / 2 - size * CIRCLE_EDGE else PresenceOffset
            Box(
                Modifier
                    .align(Alignment.BottomEnd)
                    .offset(offset, offset)
                    .size(PresenceSize)
                    .background(it, CircleShape)
                    .border(PresenceBorder, around, CircleShape),
            )
        }
    }
}

@Composable
fun SpaceTile(name: String, media: MediaRef?, open: Boolean, modifier: Modifier = Modifier) {
    val picture = avatarPicture(media, Sizes.AvatarRail)
    val shape = if (open) Shapes.Small else CircleShape
    if (picture != null) {
        Box(modifier.size(Sizes.AvatarRail)) {
            Picture(picture, Palette.Field, shape, Sizes.AvatarRail)
        }
        return
    }
    Box(
        modifier
            .size(Sizes.AvatarRail)
            .clip(shape)
            .background(if (open) Palette.Selected else Palette.Field),
        contentAlignment = Alignment.Center,
    ) {
        Line(
            tag(name),
            style = LocalType.current.label.copy(
                fontSize = fixedSize(TagSize),
                fontWeight = FontWeight.SemiBold,
            ),
            color = if (open) Palette.TextBright else Palette.TextSecondary,
        )
    }
}

@Composable
fun avatarPicture(media: MediaRef?, size: Dp): ImageBitmap? {
    val avatars = LocalAvatars.current
    if (media == null || avatars == null) {
        return null
    }
    val pixels = with(LocalDensity.current) { size.roundToPx() }
    val picture = avatars.get(media, pixels)
    if (picture == null) {
        LaunchedEffect(media, pixels, avatars.round) { avatars.load(media, pixels) }
    }
    return picture
}

@Composable
private fun Picture(picture: ImageBitmap?, fallback: Color, shape: Shape, size: Dp) {
    if (picture == null) {
        Box(
            Modifier
                .size(size)
                .background(fallback, shape),
        )
    } else {
        Image(
            picture,
            contentDescription = null,
            modifier = Modifier
                .size(size)
                .clip(shape),
            contentScale = ContentScale.Crop,
        )
    }
}

fun tag(name: String): String {
    val words = name.split(' ', '-', '_').filter { word -> word.any(Char::isLetterOrDigit) }
    val letters = if (words.size >= TAG_LETTERS) {
        words.take(TAG_LETTERS).joinToString("") { word -> word.first(Char::isLetterOrDigit).toString() }
    } else {
        name.filter(Char::isLetterOrDigit).take(TAG_LETTERS)
    }
    return letters.uppercase()
}
