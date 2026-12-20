package dev.alessiodam.kova.packs

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.Emoji
import dev.alessiodam.kova.core.ExistingImage
import dev.alessiodam.kova.core.Message
import dev.alessiodam.kova.core.MessageBody
import dev.alessiodam.kova.core.PackEdit
import dev.alessiodam.kova.core.PackUsage
import dev.alessiodam.kova.core.ShortcodeProblem
import dev.alessiodam.kova.core.Sticker
import dev.alessiodam.kova.core.shortcodeFromFileName
import dev.alessiodam.kova.core.shortcodeProblem
import dev.alessiodam.kova.picker.EmojiCell
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.Sheet

private val Cell = 56.dp
private const val SENT_ENCRYPTED =
    "This was sent encrypted. Everybody who sees a pack can open its images, so it can't go into one."

class CopySource(val emoji: Emoji, val image: ExistingImage)

fun sourceOf(emoji: Emoji) =
    CopySource(emoji, ExistingImage(emoji.key, PackUsage.EMOTICON, null, null, null, null))

fun sourceOf(sticker: Sticker) = CopySource(
    sticker.emoji,
    ExistingImage(
        sticker.emoji.key,
        PackUsage.STICKER,
        sticker.body,
        sticker.width,
        sticker.height,
        sticker.mimetype,
    ),
)

fun customEmoji(message: Message): List<CopySource> = buildList {
    when (val body = message.body) {
        is MessageBody.Image -> if (body.value.sticker && !body.value.media.hidden) {
            val image = body.value
            val name = shortcodeFromFileName(image.name)
            add(
                CopySource(
                    Emoji(image.media.key, name, image.media),
                    ExistingImage(
                        image.media.key,
                        PackUsage.STICKER,
                        image.name,
                        image.width,
                        image.height,
                        null,
                    ),
                ),
            )
        }
        is MessageBody.Text -> body.rich.blocks.flatMap { it.spans }
            .mapNotNull { span -> span.emoticon?.let { it to span.text } }
            .forEach { (media, text) -> add(sourceOf(Emoji(media.key, text.trim(':'), media))) }
        else -> Unit
    }
    message.reactions.forEach { reaction ->
        reaction.media?.takeIf { !it.hidden }?.let { add(sourceOf(Emoji(it.key, null, it))) }
    }
}.distinctBy { it.emoji.key }

@Composable
fun CopyEmojiSheet(state: AppState, sources: List<CopySource>, onClosed: () -> Unit) {
    var source by remember { mutableStateOf(sources.first()) }
    val code = rememberTextFieldState(codeOf(source))
    var problem by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { state.packs.load(null) }
    val sticker = source.image.usage == PackUsage.STICKER
    val title = if (sticker) "Copy this sticker to a pack" else "Copy this emoji to a pack"
    Sheet(onClosed, title = title) { sheet ->
        if (sources.size > 1) {
            Row {
                sources.take(6).forEach { option ->
                    Box(Modifier.size(Cell)) {
                        EmojiCell(option.emoji, Cell, {
                            source = option
                            code.edit { replace(0, length, codeOf(option)) }
                        })
                    }
                }
            }
        }
        if (source.emoji.media?.encryption != null) {
            Note(SENT_ENCRYPTED)
            return@Sheet
        }
        if (source.image.usage == PackUsage.EMOTICON) {
            val favorite = state.emoji.isFavorite(source.emoji)
            MenuRow(
                if (favorite) Icons.Star else Icons.StarOutline,
                if (favorite) "Remove from favorites" else "Add to favorites",
                { sheet.close { state.emoji.setFavorite(source.emoji, !favorite) } },
            )
        }
        Field(code, "Shortcode", keyboard = Keyboards.Url)
        Note(problem ?: "Pick the pack it goes into.")
        SectionLabel("Packs")
        val packs = state.packs.library?.packs.orEmpty().filter { it.editable }
        if (state.packs.library == null) {
            Note("Loading emoji packs")
        }
        packs.forEach { pack ->
            val there = pack.entries.any { it.emoji.key == source.emoji.key }
            ListRow(
                packName(pack),
                detail = if (there) "Already in this pack" else "${pack.entries.size} emoji",
                enabled = !there,
                onClick = {
                    if (!there) {
                        val wanted = code.trimmed().trim(':')
                        val taken = pack.entries.any { it.shortcode == wanted }
                        problem = problemText(shortcodeProblem(wanted, taken), wanted)
                        if (problem == null) {
                            sheet.close {
                                val edit = PackEdit.AddExisting(wanted, source.image)
                                state.packs.edit(pack.pack, edit)
                            }
                        }
                    }
                },
            )
        }
    }
}

private fun codeOf(source: CopySource): String {
    val given = source.emoji.shortcode?.trim(':')?.lowercase() ?: "emoji"
    return if (shortcodeProblem(given, false) == null) given else shortcodeFromFileName(given)
}

fun problemText(problem: ShortcodeProblem?, code: String): String? = when (problem) {
    null -> null
    ShortcodeProblem.EMPTY -> "Give it a shortcode."
    ShortcodeProblem.INVALID -> "Use lowercase letters, digits, _, - and + only."
    ShortcodeProblem.TAKEN -> ":$code: is already in this pack."
}
