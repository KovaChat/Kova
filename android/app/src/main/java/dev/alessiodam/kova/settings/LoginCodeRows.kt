package dev.alessiodam.kova.settings

import android.os.SystemClock
import android.view.WindowManager
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.ListRow
import kotlinx.coroutines.delay

private const val SECOND_MS = 1000L

// Not a data class, so that the code never ends up in a log.
class ShownCode(val code: String, val until: Long) {
    val left get() = (until - SystemClock.elapsedRealtime()).coerceAtLeast(0)
}

fun timeLeft(leftMs: Long): String {
    val seconds = leftMs / SECOND_MS
    return "Works once, for ${seconds / 60}:${(seconds % 60).toString().padStart(2, '0')} more."
}

@Composable
fun LoginCodeRows(state: AppState) {
    val model = state.settings
    val shown = model.loginCode
    DisposableEffect(model) { onDispose(model::forgetLoginCode) }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { model.hideLoginCode() }
    if (shown != null) {
        LoginCodeBlock(state, shown)
    } else if (state.features.loginCodes) {
        ActionRow(
            "Log in with a one-time code",
            "For another app that asks for a login code or token.",
            "Show a code",
            {
                state.overlay = Overlay.Confirm(
                    "Show a login code?",
                    "Show the code",
                    "Whoever has this code gets into your account. Only enter it in an app you trust, and never send it to anyone.",
                    danger = true,
                    onAccept = model::makeLoginCode,
                )
            },
        )
    }
}

@Composable
private fun LoginCodeBlock(state: AppState, shown: ShownCode) {
    val model = state.settings
    var left by remember(shown) { mutableLongStateOf(shown.left) }
    LaunchedEffect(shown) {
        while (left > 0) {
            delay(left % SECOND_MS + 1)
            left = shown.left
        }
        model.hideLoginCode()
    }
    val window = LocalActivity.current?.window
    DisposableEffect(window) {
        window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        onDispose { window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE) }
    }
    ListRow("Your login code", detail = timeLeft(left))
    Column(Modifier.padding(horizontal = Sizes.FieldPadding)) {
        SecretBox(shown.code, model::hideLoginCode)
    }
}
