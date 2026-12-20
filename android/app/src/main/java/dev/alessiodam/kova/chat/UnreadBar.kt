package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line

@Composable
fun UnreadBar(
    list: LazyListState,
    newestFirst: List<ChatRow>,
    modifier: Modifier = Modifier,
    onJump: () -> Unit,
) {
    val index = remember(newestFirst) {
        newestFirst.indexOfFirst { it is ChatRow.Text && it.unreadStart }
    }
    val first = newestFirst.getOrNull(index) as? ChatRow.Text ?: return
    var seen by rememberSaveable(first.key) { mutableStateOf(false) }
    val above by remember(index) {
        derivedStateOf {
            val last = list.layoutInfo.visibleItemsInfo.lastOrNull()?.index
            last != null && last < index
        }
    }
    LaunchedEffect(above) {
        if (!above && list.layoutInfo.visibleItemsInfo.isNotEmpty()) {
            seen = true
        }
    }
    if (seen || !above) {
        return
    }
    Row(
        modifier
            .fillMaxWidth()
            .background(Palette.Selected)
            .clickable(onClickLabel = "Jump to first unread", onClick = onJump)
            .defaultMinSize(minHeight = Sizes.Row)
            .padding(horizontal = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Line("New messages", style = LocalType.current.heading, color = Palette.TextBright)
        Line("since ${first.time}", Modifier.weight(1f), style = LocalType.current.label)
        Line("Jump", style = LocalType.current.label, color = Palette.TextBright)
        Glyph(Icons.ArrowUp, size = Sizes.AvatarSmall, color = Palette.TextBright)
    }
}
