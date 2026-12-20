package dev.alessiodam.kova.compose

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import dev.alessiodam.kova.state.AppState
import kotlinx.coroutines.launch

@Composable
fun rememberPicturePicker(state: AppState, onPicked: (String) -> Unit): () -> Unit {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val picker = rememberLauncherForActivityResult(PickVisualMedia()) { address ->
        if (address != null) {
            scope.launch {
                val path = copyForUpload(context, address)
                if (path == null) {
                    state.toasts.error("Couldn't read that picture.")
                } else {
                    onPicked(path)
                }
            }
        }
    }
    return { picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly)) }
}
