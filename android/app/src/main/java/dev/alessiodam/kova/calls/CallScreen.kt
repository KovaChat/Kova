package dev.alessiodam.kova.calls

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import dev.alessiodam.kova.core.CallState
import dev.alessiodam.kova.device.calls.CallDevice
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.openRoom
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Header
import dev.alessiodam.kova.ui.IconButton

private const val TILES_SHARE = 0.55f

@Composable
fun CallScreen(state: AppState, device: CallDevice) {
    val model = state.call
    val call = model.state ?: return
    val front by device.frontCamera.collectAsState()
    val view = LocalView.current
    DisposableEffect(view) {
        view.keepScreenOn = true
        onDispose { view.keepScreenOn = false }
    }
    if (model.small) {
        val tiles = tiles(call)
        val main = tiles.firstOrNull { it.key == model.focused }
            ?: tiles.firstOrNull { it.feed != null && !it.own }
            ?: tiles.firstOrNull { !it.own }
            ?: tiles.firstOrNull()
        main?.let {
            BoxWithConstraints {
                val large = maxHeight >= LargeFrom
                CallTile(it, it.own && !it.screen && front, large, Modifier.fillMaxSize()) {}
            }
        }
        return
    }
    BackHandler {
        if (model.focused != null) model.focused = null else model.show(false)
    }
    Column(
        Modifier
            .fillMaxSize()
            .background(Palette.Background)
            .windowInsetsPadding(WindowInsets.displayCutout.only(WindowInsetsSides.Horizontal))
            .imePadding(),
    ) {
        Header(
            state.placeName(call.roomId),
            detail = callStatus(model),
            back = { model.show(false) },
            backIcon = Icons.ChevronDown,
            backLabel = "Close call view",
        ) {
            if (call.camera) {
                IconButton(Icons.Replay, "Switch the camera", device::flipCamera)
            }
            IconButton(Icons.Message, "Show chat", {
                model.show(false)
                state.page = null
                state.openRoom(call.roomId)
            })
        }
        Stage(state, call, front, Modifier.weight(1f))
        Controls(state, call, device)
    }
}

@Composable
private fun Stage(state: AppState, call: CallState, front: Boolean, modifier: Modifier) {
    val model = state.call
    val sounds = model.sounds.open && call.sounds
    val typing = sounds && WindowInsets.ime.getBottom(LocalDensity.current) > 0
    val onSound = { tile: Tile -> state.overlay = Overlay.Sound(tile.userId, tile.name) }
    val screen = LocalConfiguration.current
    Box(modifier.fillMaxWidth()) {
        if (sounds && screen.screenWidthDp > screen.screenHeightDp) {
            Row {
                Tiles(call, model, front, false, Modifier.weight(1f), onSound)
                SoundPanel(state, call, Modifier.weight(1f))
            }
            return@Box
        }
        Column {
            if (!typing) {
                val share = if (sounds) TILES_SHARE else 1f
                Tiles(call, model, front, !sounds, Modifier.weight(share), onSound)
            }
            if (sounds) {
                SoundPanel(state, call, Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun Tiles(
    call: CallState,
    model: CallModel,
    front: Boolean,
    strip: Boolean,
    modifier: Modifier,
    onSound: (Tile) -> Unit,
) {
    val all = remember(call) { tiles(call) }
    val main = all.firstOrNull { it.key == model.focused }
    val mirrored = { tile: Tile -> tile.own && !tile.screen && front }
    TileStage(
        all,
        main?.key,
        strip,
        modifier
            .fillMaxWidth()
            .padding(Sizes.Gap),
    ) { tile, large ->
        CallTile(tile, mirrored(tile), large, Modifier, { onSound(tile) }) {
            model.focused = if (tile == main) null else tile.key
        }
    }
}
