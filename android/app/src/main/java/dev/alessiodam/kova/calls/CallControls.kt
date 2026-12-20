package dev.alessiodam.kova.calls

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import dev.alessiodam.kova.core.CallState
import dev.alessiodam.kova.device.calls.AudioRoute
import dev.alessiodam.kova.device.calls.CallDevice
import dev.alessiodam.kova.device.calls.RouteKind
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.RadioRow
import dev.alessiodam.kova.ui.Sheet

@Composable
fun rememberMicrophone(state: AppState): (() -> Unit) -> Unit {
    var wanted by remember { mutableStateOf<(() -> Unit)?>(null) }
    val ask = rememberLauncherForActivityResult(RequestPermission()) { allowed ->
        if (!allowed) {
            state.toasts.info("Kova may not use the microphone, so nobody hears you.")
        }
        wanted?.invoke()
        wanted = null
    }
    return { act ->
        wanted = act
        ask.launch(Manifest.permission.RECORD_AUDIO)
    }
}

@Composable
fun Controls(state: AppState, call: CallState, device: CallDevice) {
    val model = state.call
    val context = LocalContext.current
    val routing by device.routing.collectAsState()
    var choosing by remember { mutableStateOf(false) }
    val askCamera = rememberLauncherForActivityResult(RequestPermission()) { allowed ->
        if (allowed) {
            state.client.setCamera(true)
        } else {
            state.toasts.error("Kova may not use the camera. You can allow it in the settings of your phone.")
        }
    }
    val askMicrophone = rememberLauncherForActivityResult(RequestPermission()) { allowed ->
        if (allowed) device.microphoneAllowed()
    }
    val off = { on: Boolean -> if (on) Palette.Text else Palette.Error }
    FlowRow(
        Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(vertical = Sizes.Gap),
        horizontalArrangement = Arrangement.SpaceEvenly,
    ) {
        IconButton(
            if (call.muted) Icons.MicrophoneOff else Icons.Microphone,
            if (call.muted) "Unmute" else "Mute",
            {
                val allowed = context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) ==
                    PackageManager.PERMISSION_GRANTED
                if (!allowed) askMicrophone.launch(Manifest.permission.RECORD_AUDIO)
                model.toggleMute()
            },
            color = off(!call.muted),
        )
        IconButton(
            if (call.deafened) Icons.HeadphonesOff else Icons.Headphones,
            if (call.deafened) "Undeafen" else "Deafen",
            model::toggleDeafen,
            color = off(!call.deafened),
        )
        IconButton(
            if (call.camera) Icons.Video else Icons.VideoOff,
            if (call.camera) "Turn off camera" else "Turn on camera",
            {
                if (call.camera) {
                    state.client.setCamera(false)
                } else {
                    askCamera.launch(Manifest.permission.CAMERA)
                }
            },
            color = Palette.Text,
            selected = call.camera,
        )
        ShareButton(call.screenShare != null, device) { state.client.setScreenShare(null) }
        if (call.sounds) {
            IconButton(
                Icons.Music,
                "Soundboard",
                { model.sounds.toggle(call.roomId) },
                color = Palette.Text,
                selected = model.sounds.open,
            )
        }
        IconButton(
            routeIcon(routing.chosen),
            "Sound output",
            { choosing = true },
            color = Palette.Text,
        )
        IconButton(Icons.HangUp, "Disconnect", state.client::leaveCall, color = Palette.Error)
    }
    if (choosing) {
        Sheet({ choosing = false }, title = "Sound output") { sheet ->
            routing.routes.forEach { route ->
                RadioRow(routeName(route), route.kind == routing.chosen, {
                    sheet.close { device.chooseRoute(route.kind) }
                })
            }
        }
    }
}

private fun routeIcon(kind: RouteKind?): Icon = when (kind) {
    RouteKind.BLUETOOTH, RouteKind.WIRED -> Icons.Headphones
    RouteKind.EARPIECE -> Icons.Phone
    RouteKind.SPEAKER, null -> Icons.Volume
}

private fun routeName(route: AudioRoute) = when (route.kind) {
    RouteKind.BLUETOOTH -> route.name
    RouteKind.WIRED -> "Headset"
    RouteKind.EARPIECE -> "Earpiece"
    RouteKind.SPEAKER -> "Speaker"
}
