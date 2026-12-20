package dev.alessiodam.kova.members

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import dev.alessiodam.kova.chat.DrawnPicture
import dev.alessiodam.kova.chat.Filling
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.state.LocalPictures
import dev.alessiodam.kova.state.Picture
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes

private const val RATIO = 3f

@Composable
fun Banner(media: MediaRef, modifier: Modifier = Modifier, shape: Shape = Shapes.Panel) {
    val pictures = LocalPictures.current
    BoxWithConstraints(
        modifier
            .fillMaxWidth()
            .aspectRatio(RATIO)
            .clip(shape)
            .background(Palette.Field),
    ) {
        val pixels = constraints.maxWidth
        val picture = pictures?.get(media, true, pixels) ?: Picture.Loading
        if (picture == Picture.Loading) {
            LaunchedEffect(media, pixels) { pictures?.load(media, true, pixels) }
        }
        (picture as? Picture.Ready)?.let { DrawnPicture(it, filling = Filling.Covering, still = true) }
    }
}
