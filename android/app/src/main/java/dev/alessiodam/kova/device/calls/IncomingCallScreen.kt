package dev.alessiodam.kova.device.calls

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.IncomingCall
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Text

private val CallerSize = 96.dp
private val Edge = 24.dp

@Composable
fun IncomingCallScreen(call: IncomingCall, decline: () -> Unit, answer: () -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .background(Palette.Background)
            .safeDrawingPadding()
            .padding(Edge),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Spacer(Modifier.weight(1f))
        Avatar(call.userId, call.avatar, CallerSize)
        Spacer(Modifier.height(Edge))
        Text(
            call.name,
            style = LocalType.current.page,
            color = Palette.TextBright,
            align = TextAlign.Center,
            lines = 2,
        )
        Spacer(Modifier.height(Sizes.Gap))
        Text(callLabel(call), style = LocalType.current.label, color = Palette.TextSecondary)
        Spacer(Modifier.weight(2f))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
            Button("Decline", decline, Modifier.weight(1f), ButtonKind.Danger)
            Button("Answer", answer, Modifier.weight(1f), ButtonKind.Primary)
        }
    }
}
