package dev.alessiodam.kova.calls

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.media.projection.MediaProjectionConfig
import android.media.projection.MediaProjectionManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import dev.alessiodam.kova.device.calls.CallDevice
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Sheet

private val CanShareOneApp = Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM

@Composable
fun ShareButton(sharing: Boolean, device: CallDevice, stop: () -> Unit) {
    val context = LocalContext.current
    var choosing by remember { mutableStateOf(false) }
    var withSound by rememberSaveable { mutableStateOf(false) }
    val ask = rememberLauncherForActivityResult(StartActivityForResult()) { answer ->
        answer.data
            ?.takeIf { answer.resultCode == Activity.RESULT_OK }
            ?.let { device.shareScreen(it, withSound) }
    }
    val start = { wholeScreen: Boolean ->
        withSound = wholeScreen
        ask.launch(question(context, wholeScreen))
    }
    IconButton(
        Icons.ScreenShare,
        if (sharing) "Stop sharing" else "Share your screen",
        {
            when {
                sharing -> stop()
                CanShareOneApp -> choosing = true
                else -> start(true)
            }
        },
        color = Palette.Text,
        selected = sharing,
    )
    if (choosing) {
        Sheet({ choosing = false }, title = "Share your screen") { sheet ->
            MenuRow(
                null,
                "Whole screen",
                { sheet.close { start(true) } },
                detail = "With the sound of your apps.",
            )
            MenuRow(
                null,
                "One app",
                { sheet.close { start(false) } },
                detail = "Without sound. Android can't keep the sound of other apps out.",
            )
        }
    }
}

private fun question(context: Context, wholeScreen: Boolean): Intent {
    val projections = context.getSystemService(MediaProjectionManager::class.java)
    val intent = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE && wholeScreen) {
        projections.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay())
    } else {
        projections.createScreenCaptureIntent()
    }
    return intent.addFlags(Intent.FLAG_ACTIVITY_NO_USER_ACTION)
}
