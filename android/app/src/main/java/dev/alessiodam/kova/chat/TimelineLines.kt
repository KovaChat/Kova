package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Text

@Composable
fun DayLine(label: String) {
    Text(
        label,
        Modifier.padding(
            start = Sizes.FieldPadding,
            end = Sizes.FieldPadding,
            top = Sizes.Padding,
        ),
        style = LocalType.current.label,
        color = Palette.Muted,
    )
}

@Composable
fun NewLine() {
    Row(
        Modifier.padding(start = Sizes.FieldPadding, end = Sizes.FieldPadding, top = Sizes.Padding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Line("New messages", style = LocalType.current.heading, color = Palette.TextBright)
        Box(
            Modifier
                .weight(1f)
                .height(Sizes.Line)
                .background(Palette.PopoverLine),
        )
    }
}

@Composable
fun ChangeLine(row: ChatRow.Change, expanded: Boolean) {
    val actions = LocalChatActions.current
    val run = row.run
    if (run == null) {
        NoticeLine(row.icon, row.text, row.time)
        return
    }
    val head = row.key == run.head
    Column {
        if (expanded) {
            NoticeLine(row.icon, row.text, row.time)
        }
        if (head) {
            NoticeLine(
                Icons.Members,
                run.summary,
                row.time,
                Modifier
                    .clickable(
                        onClickLabel = if (expanded) "Show less" else "Show all ${run.size}",
                    ) { actions.toggleRun(run.head) }
                    .defaultMinSize(minHeight = Sizes.Row),
                if (expanded) Icons.ChevronUp else Icons.ChevronDown,
            )
        }
    }
}

@Composable
private fun NoticeLine(
    icon: Icon,
    text: String,
    time: String,
    modifier: Modifier = Modifier,
    trailing: Icon? = null,
) {
    Row(
        modifier
            .fillMaxWidth()
            .padding(horizontal = Sizes.FieldPadding, vertical = Sizes.Gap / 2),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(Sizes.AvatarTimeline), contentAlignment = Alignment.Center) {
            Glyph(icon, size = Sizes.AvatarSmall, color = Palette.Muted)
        }
        Text(
            text,
            Modifier.weight(1f, fill = false),
            style = LocalType.current.label,
            color = Palette.Muted,
            lines = 2,
        )
        Line(time, style = LocalType.current.small, color = Palette.Dim)
        trailing?.let { Glyph(it, size = Sizes.AvatarSmall, color = Palette.Dim) }
    }
}
