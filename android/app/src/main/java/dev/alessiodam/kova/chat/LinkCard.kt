package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.PreviewLink
import dev.alessiodam.kova.state.LocalPreviews
import dev.alessiodam.kova.state.Picture
import dev.alessiodam.kova.state.Preview
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Text

private val CardWidth = 420.dp
private const val DESCRIPTION_LINES = 3

@Composable
fun linkPreviews(links: List<PreviewLink>): List<Preview> {
    val previews = LocalPreviews.current ?: return emptyList()
    LaunchedEffect(links) { links.forEach(previews::load) }
    return links.mapNotNull(previews::get)
}

@Composable
fun LinkCard(preview: Preview, onShow: () -> Unit) {
    if (preview.gif != null) {
        PreviewPicture(preview)
        return
    }
    val links = LocalUriHandler.current
    val files = LocalChatActions.current.files
    Column(
        Modifier
            .padding(top = Sizes.Gap / 2)
            .widthIn(max = CardWidth)
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(Palette.Field)
            .messageTap { links.openUri(preview.url) }
            .padding(Sizes.FieldPadding),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
    ) {
        preview.site?.let { Line(it, style = LocalType.current.small) }
        preview.author?.let {
            Line(it, style = LocalType.current.small.copy(fontWeight = FontWeight.SemiBold, color = Palette.Text))
        }
        preview.title?.let { Text(it, style = LocalType.current.strong, lines = 2) }
        preview.description?.let {
            Text(it, style = LocalType.current.label, lines = DESCRIPTION_LINES)
        }
        if (preview.media?.hidden == true) {
            Button("Show picture", onShow)
        } else if (preview.video == null && (preview.picture != null || preview.media != null)) {
            PreviewPicture(preview)
        }
        preview.video?.let { VideoAttachment(it) }
        preview.audio?.let { AudioCard(it, files) }
        preview.action?.let { Button(it, { links.openUri(preview.url) }) }
    }
}

@Composable
private fun PreviewPicture(preview: Preview) {
    val links = LocalUriHandler.current
    val open = { links.openUri(preview.url) }
    val label = if (preview.gif != null) "GIF" else "Picture of the page"
    BoxWithConstraints(Modifier.padding(top = Sizes.Gap / 2)) {
        val (width, ratio) = fit(preview.width, preview.height, minOf(maxWidth, CardWidth))
        val media = preview.media
        if (preview.picture != null) {
            val picture = remember(preview) { Picture.Ready(preview.picture) }
            DrawnPicture(
                picture,
                Modifier
                    .width(width)
                    .aspectRatio(ratio)
                    .clip(Shapes.Small)
                    .messageTap(onTap = open)
                    .semantics { contentDescription = label },
                filling = Filling.Whole,
            )
        } else if (media != null) {
            RemotePicture(media, true, width, ratio, label, open)
        }
    }
}
