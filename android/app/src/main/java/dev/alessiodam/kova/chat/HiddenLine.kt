package dev.alessiodam.kova.chat

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.state.Blocks
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.TextLink

fun hiddenReason(row: ChatRow, blocks: Blocks?): String? {
    val message = (row as? ChatRow.Text)?.message ?: return null
    return if (message.own || blocks == null || message.id.value in blocks.shown) {
        null
    } else {
        blocks.person(message.senderId)
    }
}

fun hiddenRun(newestFirst: List<ChatRow>, index: Int, blocks: Blocks?): List<String> =
    (index downTo 0).asSequence()
        .map { newestFirst[it] }
        .takeWhile { hiddenReason(it, blocks) != null }
        .map { (it as ChatRow.Text).message.id.value }
        .toList()

@Composable
fun HiddenLine(reason: String, onShow: () -> Unit) {
    Row(
        Modifier.padding(horizontal = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(Icons.Ban, size = Sizes.AvatarSmall, color = Palette.Muted)
        Text(
            reason,
            Modifier.weight(1f),
            style = LocalType.current.label,
            color = Palette.Muted,
        )
        TextLink("Show", onShow)
    }
}
