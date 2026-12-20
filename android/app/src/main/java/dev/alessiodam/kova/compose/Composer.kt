package dev.alessiodam.kova.compose

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.content.consume
import androidx.compose.foundation.content.contentReceiver
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.Line

private const val MAX_LINES = 8

@Immutable
data class ComposerTask(val icon: Icon, val title: String, val text: String)

class ComposerActions(
    val send: () -> Unit,
    val add: () -> Unit,
    val emoji: () -> Unit,
    val record: () -> Unit,
    val cancelTask: () -> Unit,
)

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun Composer(
    draft: TextFieldState,
    placeholder: String,
    task: ComposerTask?,
    files: PendingFiles,
    actions: ComposerActions,
    focus: FocusRequester,
    modifier: Modifier = Modifier,
    room: Modifier = Modifier,
) {
    Column(
        modifier
            .padding(horizontal = Sizes.Gap)
            .padding(bottom = Sizes.Gap)
            .clip(Shapes.Panel)
            .background(Palette.Field)
            .then(room),
    ) {
        task?.let { TaskLine(it, actions.cancelTask) }
        if (files.files.isNotEmpty()) {
            PendingStrip(files)
        }
        Row(verticalAlignment = Alignment.Bottom) {
            IconButton(Icons.Add, "Add", actions.add)
            BasicTextField(
                draft,
                Modifier
                    .weight(1f)
                    .focusRequester(focus)
                    .contentReceiver { content ->
                        content.consume { item ->
                            item.uri?.also { files.add(listOf(it)) } != null
                        }
                    }
                    .semantics { contentDescription = placeholder },
                textStyle = LocalType.current.body,
                keyboardOptions = Keyboards.Sentences,
                lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = MAX_LINES),
                cursorBrush = SolidColor(Palette.Text),
                decorator = { input ->
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .defaultMinSize(minHeight = Sizes.Row)
                            .padding(vertical = Sizes.FieldPadding),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        if (draft.text.isEmpty()) {
                            Line(placeholder, color = Palette.Dim)
                        }
                        input()
                    }
                },
            )
            IconButton(Icons.Emoji, "Emoji, GIFs and stickers", actions.emoji)
            if (draft.text.isBlank() && files.files.isEmpty()) {
                IconButton(Icons.Microphone, "Voice message", actions.record)
            } else {
                IconButton(
                    Icons.Send,
                    "Send",
                    actions.send,
                    color = Palette.TextBright,
                    enabled = files.ready,
                )
            }
        }
    }
}

@Composable
private fun TaskLine(task: ComposerTask, onCancel: () -> Unit) {
    Row(
        Modifier.padding(start = Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(task.icon, size = Sizes.AvatarSmall)
        Column(
            Modifier
                .weight(1f)
                .padding(horizontal = Sizes.FieldPadding),
        ) {
            Line(task.title, style = LocalType.current.label, color = Palette.Text)
            if (task.text.isNotEmpty()) {
                Line(task.text, style = LocalType.current.small)
            }
        }
        IconButton(Icons.Close, "Cancel", onCancel)
    }
}
