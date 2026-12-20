package dev.alessiodam.kova.calls

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.CallState
import dev.alessiodam.kova.picker.PickerTarget
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Spinner
import dev.alessiodam.kova.ui.Text

private val EmojiSize = 28.dp

@Composable
fun SoundEditorPane(state: AppState, call: CallState, editor: SoundEditor) {
    val model = state.call.sounds
    DisposableEffect(editor) {
        state.emoji.setRoom(call.roomId)
        onDispose { state.chat?.let { state.emoji.setRoom(it.room.id) } }
    }
    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.padding(horizontal = Sizes.Gap / 2),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(Icons.ChevronLeft, "Back to the soundboard", model::leaveEditor)
            Line(
                if (editor.sound == null) "New sound" else "Edit sound",
                Modifier
                    .weight(1f)
                    .padding(horizontal = Sizes.Gap)
                    .semantics { heading() },
                style = LocalType.current.title,
            )
        }
        if (editor.sound == null && editor.draft == null) {
            Column(
                Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(Sizes.Padding, Alignment.CenterVertically),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Spinner()
                Text("Reading the file", style = LocalType.current.label)
            }
            return@Column
        }
        Column(
            Modifier
                .verticalScroll(rememberScrollState())
                .padding(bottom = Sizes.Gap),
        ) {
            editor.draft?.let { draft ->
                Cutter(draft.peaks, editor.cut, model.preview) {
                    model.stopPreview()
                    editor.cut = it
                }
            }
            Listen(model, editor)
            Row(
                Modifier.padding(Sizes.Gap),
                horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
            ) {
                EmojiButton(state, editor)
                Field(editor.name, "Name", Modifier.weight(1f))
            }
            Button(
                if (editor.saving) "Saving" else "Save",
                { model.save(editor) },
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = Sizes.Gap),
                kind = ButtonKind.Primary,
                enabled = editor.ready,
            )
        }
    }
}

@Composable
private fun Listen(model: SoundboardModel, editor: SoundEditor) = Row(
    Modifier
        .fillMaxWidth()
        .padding(start = Sizes.Gap / 2, end = Sizes.Padding),
    horizontalArrangement = Arrangement.spacedBy(Sizes.Gap),
    verticalAlignment = Alignment.CenterVertically,
) {
    val playing = model.preview != null
    IconButton(
        if (playing) Icons.Pause else Icons.Play,
        if (playing) "Stop" else "Play",
        { if (playing) model.stopPreview() else model.preview(editor) },
        color = Palette.Text,
    )
    Text("Only you hear this.", Modifier.weight(1f), style = LocalType.current.label, color = Palette.Muted)
    if (editor.draft != null) {
        Line(
            secondsLabel(editor.cut.part.length),
            style = LocalType.current.small.copy(fontSize = LocalType.current.label.fontSize),
            color = Palette.Text,
        )
    }
}

@Composable
private fun EmojiButton(state: AppState, editor: SoundEditor) {
    val emoji = editor.emoji
    Box(
        Modifier
            .size(Sizes.Row)
            .clip(Shapes.Small)
            .background(Palette.Field)
            .clickable(role = Role.Button) {
                state.overlay = Overlay.Picker(
                    PickerTarget(
                        { editor.emoji = it.key },
                        remove = emoji?.let { { editor.emoji = null } },
                    ),
                )
            }
            .semantics {
                contentDescription = if (emoji == null) "Choose an emoji" else "Change the emoji"
            },
        contentAlignment = Alignment.Center,
    ) {
        if (emoji == null) Glyph(Icons.Emoji) else SoundSymbol(emoji, EmojiSize)
    }
}
