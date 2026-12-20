package dev.alessiodam.kova.compose

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.activity.result.contract.ActivityResultContracts.TakePicture
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.FileProvider
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Sheet
import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

private const val PHOTO_FOLDER = "uploads/camera"
private val PhotoName = DateTimeFormatter.ofPattern("'photo-'yyyyMMdd-HHmmss'.jpg'")

class Pickers(
    val photos: () -> Unit,
    val files: () -> Unit,
    val camera: () -> Unit,
)

@Composable
fun rememberPickers(onPicked: (List<Uri>) -> Unit, onError: (String) -> Unit): Pickers {
    val context = LocalContext.current
    var photo by rememberSaveable { mutableStateOf<Uri?>(null) }
    val photos = rememberLauncherForActivityResult(PickMultipleVisualMedia(), onPicked)
    val files = rememberLauncherForActivityResult(OpenMultipleDocuments(), onPicked)
    val camera = rememberLauncherForActivityResult(TakePicture()) { taken ->
        photo?.takeIf { taken }?.let { onPicked(listOf(it)) }
    }
    val takePhoto = {
        val address = photoAddress(context)
        photo = address
        try {
            camera.launch(address)
        } catch (_: ActivityNotFoundException) {
            onError("There is no camera app on this phone.")
        }
    }
    val permission = rememberLauncherForActivityResult(RequestPermission()) { allowed ->
        if (allowed) takePhoto() else onError("Kova is not allowed to use the camera.")
    }
    return Pickers(
        photos = { photos.launch(PickVisualMediaRequest()) },
        files = { files.launch(arrayOf("*/*")) },
        camera = {
            if (needsCameraPermission(context)) {
                permission.launch(Manifest.permission.CAMERA)
            } else {
                takePhoto()
            }
        },
    )
}

private fun needsCameraPermission(context: Context): Boolean {
    val info = context.packageManager.getPackageInfo(
        context.packageName,
        PackageManager.GET_PERMISSIONS,
    )
    val declared = Manifest.permission.CAMERA in info.requestedPermissions.orEmpty()
    return declared && context.checkSelfPermission(Manifest.permission.CAMERA) !=
        PackageManager.PERMISSION_GRANTED
}

private fun photoAddress(context: Context): Uri {
    val folder = File(context.cacheDir, PHOTO_FOLDER).apply { mkdirs() }
    val file = File(folder, PhotoName.format(LocalDateTime.now()))
    return FileProvider.getUriForFile(context, "${context.packageName}.files", file)
}

@Composable
fun AddSheet(
    pickers: Pickers,
    onDirect: (() -> Unit)?,
    onPoll: (() -> Unit)?,
    onLocation: () -> Unit,
    onClosed: () -> Unit,
) {
    Sheet(onClosed) { sheet ->
        onDirect?.let { MenuRow(Icons.Forward, "Send directly", { sheet.close(it) }) }
        MenuRow(Icons.File, "Upload a file", { sheet.close(pickers.files) })
        MenuRow(Icons.Image, "Photos and videos", { sheet.close(pickers.photos) })
        MenuRow(Icons.ImagePlus, "Take a photo", { sheet.close(pickers.camera) })
        onPoll?.let { MenuRow(Icons.Poll, "Start a poll", { sheet.step(it) }, opens = true) }
        MenuRow(Icons.MapMarker, "Share a location", { sheet.step(onLocation) }, opens = true)
    }
}
