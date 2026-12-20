package dev.alessiodam.kova.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes

private val PromptWidth = 440.dp

@Composable
fun Prompt(
    title: String,
    accept: String,
    onAccept: () -> Unit,
    onClose: () -> Unit,
    hint: String? = null,
    danger: Boolean = false,
    plain: Boolean = false,
    enabled: Boolean = true,
    cancel: String? = "Cancel",
    error: String? = null,
    content: (@Composable ColumnScope.() -> Unit)? = null,
) {
    Dialog(onClose, DialogProperties(usePlatformDefaultWidth = false)) {
        Column(
            Modifier
                .padding(Sizes.Padding)
                .widthIn(max = PromptWidth)
                .fillMaxWidth()
                .clip(Shapes.Panel)
                .background(Palette.Surface)
                .border(Sizes.Line, Palette.PopoverLine, Shapes.Panel)
                .verticalScroll(rememberScrollState())
                .padding(Sizes.Padding),
            verticalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        ) {
            Text(title, style = LocalType.current.title)
            hint?.let { Text(it, style = LocalType.current.label) }
            content?.invoke(this)
            error?.let { Text(it, style = LocalType.current.label, color = Palette.Error) }
            FlowRow(
                Modifier.align(Alignment.End),
                horizontalArrangement = Arrangement.spacedBy(Sizes.Gap, Alignment.End),
                verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
            ) {
                cancel?.let { Button(it, onClose, kind = ButtonKind.Quiet) }
                Button(
                    accept,
                    onAccept,
                    kind = when {
                        danger -> ButtonKind.Danger
                        plain -> ButtonKind.Plain
                        else -> ButtonKind.Primary
                    },
                    enabled = enabled,
                )
            }
        }
    }
}
