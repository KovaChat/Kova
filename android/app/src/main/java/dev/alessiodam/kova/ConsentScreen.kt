package dev.alessiodam.kova

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.TextLink
import dev.alessiodam.kova.ui.Wordmark

private const val DETAILS = "https://kova.alessiodam.dev/privacy/#problem-reports"
private val Edge = 24.dp
private val TextWidth = 460.dp

@Composable
fun ConsentScreen(onOpen: (String) -> Unit, onAnswer: (share: Boolean) -> Unit) = FirstRunPage(
    buttons = {
        Button("No thanks", { onAnswer(false) }, Modifier.fillMaxWidth())
        Button(
            "Share reports",
            { onAnswer(true) },
            Modifier.fillMaxWidth(),
            kind = ButtonKind.Primary,
        )
    },
) {
    Wordmark()
    Text(
        "Help make Kova better?",
        Modifier.semantics { heading() },
        style = LocalType.current.page,
    )
    Text("When Kova crashes, freezes or can't do something, it can send an anonymous report. That helps the development of Kova by a LOT, because without it nobody knows what went wrong.")
    Fact("Sent", "What went wrong and where in the code, the version of Kova, and details of your system, like its version and the model of your phone.")
    Fact("Never sent", "Your messages, names, rooms, files and account.")
    Text("Reports go to our own server, not to an analytics company. You can change your mind in the settings under Privacy.")
    TextLink("Read exactly what is sent", { onOpen(DETAILS) })
}

@Composable
fun FirstRunPage(
    buttons: @Composable ColumnScope.() -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    BackHandler {}
    Box(
        Modifier
            .fillMaxSize()
            .background(Palette.Background)
            .safeDrawingPadding(),
        contentAlignment = Alignment.TopCenter,
    ) {
        Column(
            Modifier
                .widthIn(max = TextWidth)
                .fillMaxHeight()
                .padding(Edge),
            verticalArrangement = Arrangement.spacedBy(Sizes.Padding),
        ) {
            Column(
                Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(Sizes.Padding, Alignment.CenterVertically),
                content = content,
            )
            Column(verticalArrangement = Arrangement.spacedBy(Sizes.Gap), content = buttons)
        }
    }
}

@Composable
private fun Fact(label: String, value: String) = Column {
    Text(label, style = LocalType.current.label, color = Palette.Muted)
    Text(value)
}
