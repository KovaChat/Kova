package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.text.RichTextView
import dev.alessiodam.kova.core.Deletion
import dev.alessiodam.kova.core.File
import dev.alessiodam.kova.core.Image
import dev.alessiodam.kova.core.MediaVisibility
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.SendState
import dev.alessiodam.kova.core.Video
import dev.alessiodam.kova.media.Caption
import dev.alessiodam.kova.media.Use
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Text

private val CardWidth = 420.dp

@Composable
fun MessageContent(row: ChatRow.Text, revealed: Set<Int>) {
    val message = row.message
    val color = when {
        message.state == SendState.SENDING -> Palette.Dim
        message.state == SendState.FAILED -> Palette.Error
        message.notice -> Palette.TextSecondary
        else -> Palette.Text
    }
    val previews = linkPreviews(message.links)
    val onlyLink = message.links.size == 1 &&
        previews.any { it.gif != null && plainOf(message).trim() == it.url }
    val words = @Composable {
        row.text?.takeIf { !onlyLink }
            ?.let { RichTextView(it, revealed, LocalType.current.body.copy(color = color)) }
    }
    if (message.body !is MessageBody.Gallery) {
        words()
    }
    val actions = LocalChatActions.current
    val hidden = message.media == MediaVisibility.HIDDEN
    val show = { actions.showMedia(message.id, true) }
    when (val body = message.body) {
        is MessageBody.Text -> Unit
        is MessageBody.Image -> PictureOf(body.value, captionOf(row), hidden, show)
        is MessageBody.Video -> VideoOf(body.value, hidden, show)
        is MessageBody.Audio -> AudioCard(body.value, actions.files)
        is MessageBody.File -> FileCard(body.value)
        is MessageBody.Gallery -> {
            GalleryContent(row, body)
            words()
        }
        is MessageBody.Poll -> PollCard(body.value, message.id, message.own)
        is MessageBody.Location -> {
            val links = LocalUriHandler.current
            val open = body.place?.let { place -> { links.openUri(mapLink(place)) } }
            Card(Icons.MapMarker, body.text, "Opens openstreetmap.org in your browser, which then knows the place", open)
        }
        is MessageBody.Undecryptable -> Muted(undecryptableText(body.value))
        is MessageBody.Redacted -> Muted(deletedText(body.value, message))
        MessageBody.Unsupported -> Muted("Kova can't show this message.")
    }
    previews.forEach { LinkCard(it, show) }
}

@Composable
private fun PictureOf(image: Image, caption: Caption, hidden: Boolean, onShow: () -> Unit) =
    if (hidden) HiddenPicture(image, onShow) else PictureAttachment(image, caption)

@Composable
private fun VideoOf(video: Video, hidden: Boolean, onShow: () -> Unit) =
    if (hidden) HiddenVideo(video, onShow) else VideoAttachment(video)

private fun deletedText(deletion: Deletion, message: Message): String {
    val by = deletion.by?.takeIf { it != message.senderId }
    val text = when {
        by != null -> "Deleted by ${localPart(by)}."
        message.own -> "You deleted this message."
        else -> "Message deleted."
    }
    val reason = deletion.reason?.trim().orEmpty()
    return if (reason.isEmpty()) text else "$text Reason: $reason"
}

@Composable
private fun Muted(text: String) = Text(text, color = Palette.Muted)

fun loadingText(progress: Float) = "Loading ${(progress * 100).toInt()}%"

@Composable
fun FileCard(file: File) {
    val actions = LocalChatActions.current
    val progress = actions.files.loading[file.media.key]
    val detail = progress?.let(::loadingText) ?: sizeLabel(file.size)
    Card(Icons.File, file.name, detail, { actions.useFile(file.media, file.name, Use.Open) }) {
        IconButton(
            Icons.Download,
            "Download ${file.name}",
            { actions.useFile(file.media, file.name, Use.Save) },
        )
    }
}

@Composable
fun Card(
    icon: Icon,
    title: String,
    detail: String,
    onClick: (() -> Unit)?,
    trailing: @Composable () -> Unit = {},
) {
    Row(
        Modifier
            .padding(top = Sizes.Gap / 2)
            .widthIn(max = CardWidth)
            .clip(Shapes.Small)
            .background(Palette.Field)
            .then(onClick?.let { Modifier.messageTap(onTap = it) } ?: Modifier)
            .defaultMinSize(minHeight = Sizes.Row)
            .padding(start = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(icon)
        Column(
            Modifier
                .weight(1f, fill = false)
                .padding(vertical = Sizes.Gap)
                .padding(end = Sizes.FieldPadding),
        ) {
            Text(title, lines = 2)
            if (detail.isNotEmpty()) {
                Text(detail, style = LocalType.current.small)
            }
        }
        trailing()
    }
}
