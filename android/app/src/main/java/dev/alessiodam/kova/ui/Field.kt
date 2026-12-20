package dev.alessiodam.kova.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldDecorator
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes

private val Address = KeyboardOptions(
    capitalization = KeyboardCapitalization.None,
    autoCorrectEnabled = false,
    keyboardType = KeyboardType.Uri,
    imeAction = ImeAction.Next,
)

object Keyboards {
    val Url = Address
    val Email = Address.copy(keyboardType = KeyboardType.Email)
    val Phone = Address.copy(keyboardType = KeyboardType.Phone)
    val Name = Address.copy(keyboardType = KeyboardType.Ascii)
    val Number = Address.copy(keyboardType = KeyboardType.Number)
    val Search = KeyboardOptions(imeAction = ImeAction.Search)
    val Sentences = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences)
}

@Composable
fun Field(
    state: TextFieldState,
    placeholder: String,
    modifier: Modifier = Modifier,
    keyboard: KeyboardOptions = Keyboards.Sentences,
    lines: TextFieldLineLimits = TextFieldLineLimits.SingleLine,
    icon: Icon? = null,
    enabled: Boolean = true,
    onDone: (() -> Unit)? = null,
    trailing: @Composable () -> Unit = {},
) {
    BasicTextField(
        state = state,
        modifier = modifier
            .fillMaxWidth()
            .semantics { contentDescription = placeholder },
        enabled = enabled,
        textStyle = LocalType.current.body,
        keyboardOptions = if (onDone == null) keyboard else keyboard.forAction(),
        onKeyboardAction = onDone?.let { done -> KeyboardActionHandler { done() } },
        lineLimits = lines,
        cursorBrush = SolidColor(Palette.Text),
        decorator = decorator(state, placeholder, icon, trailing),
    )
}

@Composable
fun SecretField(
    state: TextFieldState,
    placeholder: String,
    modifier: Modifier = Modifier,
    onDone: (() -> Unit)? = null,
) {
    var shown by rememberSaveable { mutableStateOf(false) }
    BasicSecureTextField(
        state = state,
        modifier = modifier
            .fillMaxWidth()
            .semantics { contentDescription = placeholder },
        textStyle = LocalType.current.body,
        keyboardOptions = KeyboardOptions(
            autoCorrectEnabled = false,
            keyboardType = KeyboardType.Password,
            imeAction = if (onDone == null) ImeAction.Next else ImeAction.Go,
        ),
        onKeyboardAction = onDone?.let { done -> KeyboardActionHandler { done() } },
        textObfuscationMode = if (shown) {
            TextObfuscationMode.Visible
        } else {
            TextObfuscationMode.RevealLastTyped
        },
        cursorBrush = SolidColor(Palette.Text),
        decorator = decorator(state, placeholder, null) {
            IconButton(
                if (shown) Icons.EyeOff else Icons.Eye,
                if (shown) "Hide what you typed" else "Show what you typed",
                onClick = { shown = !shown },
            )
        },
    )
}

private fun KeyboardOptions.forAction() = if (imeAction == ImeAction.Search) {
    this
} else {
    copy(imeAction = ImeAction.Go)
}

private fun decorator(
    state: TextFieldState,
    placeholder: String,
    icon: Icon?,
    trailing: @Composable () -> Unit,
) = TextFieldDecorator { input ->
    Row(
        Modifier
            .defaultMinSize(minHeight = Sizes.Row)
            .clip(Shapes.Small)
            .background(Palette.Field)
            .padding(start = Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        icon?.let { Glyph(it, Modifier.padding(end = Sizes.Gap), color = Palette.Muted) }
        Box(
            Modifier
                .weight(1f)
                .padding(vertical = Sizes.Gap),
        ) {
            if (state.text.isEmpty()) {
                Line(placeholder, color = Palette.Dim)
            }
            input()
        }
        trailing()
    }
}
