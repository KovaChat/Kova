package dev.alessiodam.kova.settings

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.PersistableBundle
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import dev.alessiodam.kova.R
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Prompt
import dev.alessiodam.kova.ui.SecretField
import dev.alessiodam.kova.ui.Text

private const val KEEP =
    "You need this key to read encrypted messages on a new device. Keep it somewhere safe."
const val WORKING = "Working"

// ClipDescription.EXTRA_IS_SENSITIVE, which Android 10 to 12 don't have yet.
private const val SENSITIVE = "android.content.extra.IS_SENSITIVE"

enum class KeyPlace { SetUp, Show, Backup, Change, Reset }

@Composable
fun SecretBox(secret: String, onHide: () -> Unit) {
    val context = LocalContext.current
    Column(
        Modifier
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(Palette.Field),
    ) {
        SelectionContainer {
            Text(
                secret,
                Modifier.padding(Sizes.FieldPadding),
                style = LocalType.current.code,
                color = Palette.TextBright,
            )
        }
        Row {
            Button("Copy", { copySecret(context, secret) }, kind = ButtonKind.Quiet, icon = Icons.Copy)
            Button("Hide", onHide, kind = ButtonKind.Quiet, icon = Icons.EyeOff)
        }
    }
}

fun copySecret(context: Context, secret: String) {
    val clip = ClipData.newPlainText(context.getString(R.string.app_name), secret)
    clip.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, true) }
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
}

@Composable
fun KeyBlock(state: AppState, place: KeyPlace) {
    val model = state.settings
    val key = model.recoveryKey?.takeIf { model.keyPlace == place } ?: return
    Column(
        Modifier
            .padding(horizontal = Sizes.FieldPadding)
            .padding(bottom = Sizes.Gap),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        SecretBox(key, model::hideKey)
        Text(KEEP, style = LocalType.current.label, color = Palette.Muted)
    }
}

@Composable
fun UnlockKey(state: AppState) {
    ListRow(
        "Unlock with your recovery key",
        detail = "Enter the key you saved when you set up recovery. It is then kept on this phone so it unlocks by itself.",
    )
    KeyField(state, "Unlock", "Unlocking")
}

@Composable
fun AddKey(state: AppState) {
    var open by remember { mutableStateOf(false) }
    ActionRow(
        "Add your recovery key",
        "This phone doesn't have it yet. Kova needs it to sync your drafts. Another device shows it in the same place.",
        "Add",
        { open = true },
        primary = true,
        enabled = !open,
    )
    if (open) {
        KeyField(state, "Add", "Adding")
    }
}

@Composable
private fun KeyField(state: AppState, accept: String, working: String) {
    val key = rememberTextFieldState()
    val model = state.settings
    val unlock = {
        if (key.text.isNotEmpty() && !model.unlocking) {
            model.unlocking = true
            model.unlockProblem = null
            state.client.recover(key.trimmed())
        }
    }
    Column(
        Modifier
            .padding(horizontal = Sizes.FieldPadding)
            .padding(bottom = Sizes.Gap),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        SecretField(key, "Recovery key", onDone = unlock)
        model.unlockProblem?.let { Text(it, style = LocalType.current.label, color = Palette.Error) }
        Button(
            if (model.unlocking) working else accept,
            unlock,
            Modifier.fillMaxWidth(),
            kind = ButtonKind.Primary,
            enabled = key.text.isNotEmpty() && !model.unlocking,
        )
    }
}

@Composable
fun RecoveryKeyPrompt(state: AppState, key: String) {
    val close = state.settings::hideKey
    Prompt(
        "Save your recovery key",
        "Done",
        close,
        close,
        hint = KEEP,
        cancel = null,
    ) {
        SelectionContainer {
            Text(key, style = LocalType.current.code, color = Palette.TextBright)
        }
        Button("Copy", { copySecret(state.context, key) }, icon = Icons.Copy)
    }
}
