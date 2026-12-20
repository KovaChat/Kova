package dev.alessiodam.kova.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.state.decodeSmall
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private val TileSize = 64.dp

@Composable
fun PictureTile(path: String?, label: String, onClick: () -> Unit) {
    val pixels = with(LocalDensity.current) { TileSize.roundToPx() }
    val picture by produceState<ImageBitmap?>(null, path) {
        value = path?.let { withContext(Dispatchers.IO) { decodeSmall(File(it), pixels) } }
    }
    Box(
        Modifier
            .size(TileSize)
            .clip(CircleShape)
            .background(Palette.Field)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        val shown = picture
        if (shown == null) {
            Glyph(Icons.ImagePlus)
        } else {
            Image(shown, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        }
    }
}
