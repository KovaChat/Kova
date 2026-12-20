package dev.alessiodam.kova.calls

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import dev.alessiodam.kova.core.CallElsewhere
import dev.alessiodam.kova.core.IncomingCall
import dev.alessiodam.kova.device.DeviceEvents
import dev.alessiodam.kova.device.calls.callLabel
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.openRoom
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Glyph

private const val LARGE_TEXT = 1.3f

@Composable
fun CallSlot(state: AppState, device: DeviceEvents?, full: Boolean, content: @Composable () -> Unit) {
    val model = state.call
    val incoming = device?.incomingCall?.collectAsState()?.value.takeIf { !model.small }
    val elsewhere = model.elsewhere.takeIf { model.state == null }
    val running = model.state != null && !full
    Column(Modifier.fillMaxSize()) {
        when {
            incoming != null -> IncomingBar(state, incoming)
            running -> CallBar(state)
            elsewhere != null -> ElsewhereBar(state, elsewhere)
        }
        val taken = incoming != null || running || elsewhere != null
        Box(if (taken) Modifier.consumeWindowInsets(WindowInsets.statusBars) else Modifier) { content() }
    }
}

@Composable
private fun IncomingBar(state: AppState, call: IncomingCall) {
    val withMicrophone = rememberMicrophone(state)
    val buttons: @Composable () -> Unit = {
        Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
            Button("Decline", state.client::declineCall, kind = ButtonKind.Danger)
            Button("Answer", {
                withMicrophone {
                    state.client.answerCall()
                    state.openRoom(call.roomId)
                }
            }, kind = ButtonKind.Primary)
        }
    }
    val large = LocalDensity.current.fontScale > LARGE_TEXT
    Column(
        Modifier
            .background(Palette.Field)
            .semantics { liveRegion = LiveRegionMode.Assertive },
    ) {
        Bar(Modifier) {
            Avatar(call.userId, call.avatar, Sizes.AvatarTimeline)
            Names(call.name, callLabel(call))
            if (!large) buttons()
        }
        if (large) {
            Box(Modifier.padding(start = Sizes.Padding, bottom = Sizes.Gap)) { buttons() }
        }
    }
}

@Composable
private fun ElsewhereBar(state: AppState, call: CallElsewhere) {
    val withMicrophone = rememberMicrophone(state)
    Bar(Modifier.clickable(onClickLabel = "Open the room") { state.openRoom(call.roomId) }) {
        Glyph(Icons.Volume, color = Palette.Muted)
        Names(state.placeName(call.roomId), "On ${call.device}")
        Button("Move here", { withMicrophone { state.client.moveCall(call.roomId) } })
    }
}
