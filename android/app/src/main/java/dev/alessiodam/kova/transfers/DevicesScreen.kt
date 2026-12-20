package dev.alessiodam.kova.transfers

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.chat.DayLine
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.closeRoom
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.Header
import dev.alessiodam.kova.ui.Text

const val MY_DEVICES = "my-devices"
private val TextWidth = 420.dp
private val BigIcon = 32.dp

@Composable
fun DevicesScreen(state: AppState) {
    val own = state.people.userId
    val list = rememberLazyListState()
    val newestFirst by remember(state.transfers, own) {
        derivedStateOf {
            state.transfers.entries.filter { it.transfer.userId == own }
                .map { Spot(it.id, it.turn(own)) }
                .sortedByDescending { it.atMs }
        }
    }
    val newest = newestFirst.firstOrNull()
    LaunchedEffect(newest) { if (newest != null) list.scrollToItem(0) }
    val send = rememberDirectSend(state, own) {}
    Column(
        Modifier
            .fillMaxSize()
            .background(Palette.Background),
    ) {
        Header("My devices", back = state::closeRoom)
        if (newest == null) {
            NoTransfers(send, Modifier.weight(1f))
        } else {
            LazyColumn(
                Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                list,
                reverseLayout = true,
                contentPadding = PaddingValues(vertical = Sizes.Gap),
            ) {
                itemsIndexed(newestFirst, { _, spot -> spot.id }) { index, spot ->
                    val day = state.clock.day(spot.atMs)
                    Column {
                        if (newestFirst.getOrNull(index + 1)?.let { state.clock.day(it.atMs) } != day) {
                            DayLine(day)
                        }
                        TransferRow(state, spot, spot.atMs)
                    }
                }
            }
            Button(
                "Send a file",
                send,
                Modifier
                    .navigationBarsPadding()
                    .padding(Sizes.Gap)
                    .fillMaxWidth(),
                icon = Icons.Send,
            )
        }
    }
}

@Composable
private fun NoTransfers(send: () -> Unit, modifier: Modifier) {
    BoxWithConstraints(modifier.fillMaxWidth()) {
        Box(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .heightIn(min = maxHeight)
                .navigationBarsPadding()
                .padding(Sizes.Padding),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                Modifier.widthIn(max = TextWidth),
                verticalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
            ) {
                Box(
                    Modifier
                        .size(Sizes.AvatarCard)
                        .background(Palette.Field, Shapes.Panel),
                    contentAlignment = Alignment.Center,
                ) { Glyph(Icons.Send, size = BigIcon) }
                Text("Send files to your other devices", style = LocalType.current.title)
                Text("Files you send here go straight to your other device.", color = Palette.Muted)
                Button("Send a file", send, icon = Icons.File)
            }
        }
    }
}
