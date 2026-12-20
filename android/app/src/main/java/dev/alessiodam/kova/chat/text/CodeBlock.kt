package dev.alessiodam.kova.chat.text

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.LocalChatActions
import dev.alessiodam.kova.core.Fold
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Text

/** Keeps the top of a message in place while it grows by some pixels, the list holds its bottom. */
val LocalGrowDown = staticCompositionLocalOf<(Int) -> Unit> { {} }

@Composable
fun CodeBlock(part: TextPart.Plain, revealed: Set<Int>) {
    val actions = LocalChatActions.current
    val growDown = LocalGrowDown.current
    val fold = part.block.fold
    var open by rememberSaveable { mutableStateOf(false) }
    var lineHeight by remember { mutableIntStateOf(0) }
    Row(
        Modifier
            .padding(vertical = Sizes.Gap / 2)
            .clip(Shapes.Small)
            .background(Palette.Surface)
            .fillMaxWidth(),
    ) {
        Column(Modifier.weight(1f)) {
            Column(
                Modifier
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = Sizes.FieldPadding)
                    .padding(
                        top = Sizes.FieldPadding,
                        bottom = if (fold == null) Sizes.FieldPadding else 0.dp,
                    ),
            ) {
                part.block.language?.let { Text(it, style = LocalType.current.small) }
                PassageText(
                    part.passage,
                    revealed,
                    LocalType.current.code,
                    wraps = false,
                    end = fold?.end?.toInt()?.takeIf { !open },
                    onLayout = { lineHeight = it.size.height / it.lineCount },
                )
            }
            fold?.let {
                FoldRow(it, open) {
                    if (!open) {
                        growDown(lineHeight * it.hiddenLines.toInt())
                    }
                    open = !open
                }
            }
        }
        IconButton(
            Icons.Copy,
            "Copy code",
            { actions.copy(plainText(part.block)) },
            color = Palette.Muted,
        )
    }
}

@Composable
private fun FoldRow(fold: Fold, open: Boolean, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = Sizes.Row)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = Sizes.FieldPadding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(if (open) Icons.ChevronUp else Icons.ChevronDown, size = Sizes.Padding)
        Text(
            if (open) "Show less" else fold.label,
            style = LocalType.current.label,
            color = Palette.TextSecondary,
        )
    }
}
