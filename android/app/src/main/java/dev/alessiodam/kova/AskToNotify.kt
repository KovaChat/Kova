package dev.alessiodam.kova

import android.Manifest
import android.app.NotificationManager
import android.content.Context
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import dev.alessiodam.kova.rooms.AskLine
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.Icons

fun mayNotify(context: Context) =
    context.getSystemService(NotificationManager::class.java).areNotificationsEnabled()

@Composable
fun AskToNotify(state: AppState) {
    val context = LocalContext.current
    val ask = rememberLauncherForActivityResult(RequestPermission()) {}
    val missing = remember { !mayNotify(context) }
    val view = state.rooms.view
    val ready = !view.loading && view.own != null
    if (!missing || state.preferences.askedToNotify || !ready) {
        return
    }
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        return
    }
    AskLine(
        Icons.BellOutline,
        "Turn on notifications",
        "For new messages and calls.",
        {
            state.preferences.notifyAsked()
            ask.launch(Manifest.permission.POST_NOTIFICATIONS)
        },
        state.preferences::notifyAsked,
    )
}
