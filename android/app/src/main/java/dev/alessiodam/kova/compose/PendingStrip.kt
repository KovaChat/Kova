package dev.alessiodam.kova.compose

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.sizeLabel
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Line

private val CardWidth = 220.dp
private val PreviewSize = 48.dp

@Composable
fun PendingStrip(files: PendingFiles) {
    LazyRow(
        Modifier.fillMaxWidth(),
        contentPadding = PaddingValues(Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        items(files.files, { it.id }) { PendingCard(it) { files.remove(it) } }
    }
}

@Composable
private fun PendingCard(pending: Pending, onRemove: () -> Unit) {
    Row(
        Modifier
            .width(CardWidth)
            .clip(Shapes.Small)
            .background(Palette.Selected),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(PreviewSize), contentAlignment = Alignment.Center) {
            if (pending.preview == null) {
                Glyph(Icons.File)
            } else {
                Image(
                    pending.preview,
                    null,
                    Modifier.size(PreviewSize),
                    contentScale = ContentScale.Crop,
                )
            }
        }
        Column(
            Modifier
                .weight(1f)
                .padding(start = Sizes.Gap),
        ) {
            Line(pending.name, style = LocalType.current.label, color = Palette.Text)
            Line(sizeLabel(pending.size), style = LocalType.current.small)
        }
        IconButton(Icons.Close, "Remove ${pending.name}", onRemove)
    }
}
