package dev.alessiodam.kith.settings

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import dev.alessiodam.kith.R
import dev.alessiodam.kith.state.AppState
import dev.alessiodam.kith.state.openLink
import dev.alessiodam.kith.theme.Icon
import dev.alessiodam.kith.theme.Icons
import dev.alessiodam.kith.theme.LocalType
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Shapes
import dev.alessiodam.kith.theme.Sizes
import dev.alessiodam.kith.ui.Button
import dev.alessiodam.kith.ui.ButtonKind
import dev.alessiodam.kith.ui.Glyph
import dev.alessiodam.kith.ui.Text

private const val SPONSORS = "https://github.com/sponsors/alessiodam"
private const val KO_FI = "https://ko-fi.com/alessiodam"
private val MarkSize = 56.dp
private val CardMinWidth = 220.dp

@Composable
fun SupportPage(state: AppState, back: () -> Unit) = SettingsPage(
    "Support Kith",
    "Kith is free, open source and has no ads or trackers. Donations keep it that way.",
    back,
) {
    Column(
        Modifier.padding(vertical = Sizes.Gap),
        verticalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
    ) {
        Intro()
        Ways(state)
    }
    Group("Where the money goes") {
        Fact("Servers", "The push server for phones, the call server and the website.")
        Fact("Time", "More features, faster fixes and support for more platforms.")
    }
    Group("Other ways to help") {
        ProblemReportsRow(state)
        ActionRow(
            "Report a bug",
            "Tell us what went wrong, so it gets fixed.",
            "Report a bug",
            { state.openLink(NEW_BUG) },
        )
        ActionRow(
            "Star Kith on GitHub",
            "It helps other people find Kith.",
            "Open GitHub",
            { state.openLink(SOURCE) },
        )
    }
}

@Composable
private fun Intro() {
    Row(
        Modifier
            .fillMaxWidth()
            .background(Palette.Surface, Shapes.Panel)
            .padding(Sizes.Padding),
        horizontalArrangement = Arrangement.spacedBy(Sizes.Padding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Image(painterResource(R.drawable.ic_mark), contentDescription = null, Modifier.size(MarkSize))
        Column {
            Text("Thank you for using Kith", style = LocalType.current.strong, color = Palette.TextBright)
            Text(
                "Every donation, big or small, goes into Kith and helps it grow.",
                color = Palette.TextSecondary,
            )
        }
    }
}

@Composable
private fun Ways(state: AppState) {
    val sponsors: @Composable (Modifier) -> Unit = { modifier ->
        Way(
            Icons.Heart,
            "GitHub Sponsors",
            "Give monthly or once with your GitHub account.",
            modifier,
        ) {
            Button("Sponsor on GitHub", { state.openLink(SPONSORS) }, kind = ButtonKind.Primary)
        }
    }
    val koFi: @Composable (Modifier) -> Unit = { modifier ->
        Way(
            Icons.Star,
            "Ko-fi",
            "Give once by card or PayPal. You don't need an account.",
            modifier,
        ) { Button("Open Ko-fi", { state.openLink(KO_FI) }) }
    }
    BoxWithConstraints {
        if (maxWidth >= CardMinWidth * 2 + Sizes.FieldPadding) {
            Row(
                Modifier.height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
            ) {
                sponsors(Modifier.weight(1f).fillMaxHeight())
                koFi(Modifier.weight(1f).fillMaxHeight())
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(Sizes.FieldPadding)) {
                sponsors(Modifier.fillMaxWidth())
                koFi(Modifier.fillMaxWidth())
            }
        }
    }
}

@Composable
private fun Way(
    icon: Icon,
    title: String,
    text: String,
    modifier: Modifier,
    action: @Composable () -> Unit,
) {
    Column(
        modifier
            .background(Palette.Field, Shapes.Panel)
            .padding(Sizes.Padding),
        verticalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
    ) {
        Glyph(icon, color = Palette.Accent)
        Text(title, style = LocalType.current.strong, color = Palette.TextBright)
        Text(text, color = Palette.TextSecondary)
        action()
    }
}
