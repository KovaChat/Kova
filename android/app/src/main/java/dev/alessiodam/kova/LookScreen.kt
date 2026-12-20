package dev.alessiodam.kova

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import dev.alessiodam.kova.chat.Clock
import dev.alessiodam.kova.chat.SenderLine
import dev.alessiodam.kova.chat.groupGap
import dev.alessiodam.kova.state.Choices
import dev.alessiodam.kova.state.LocalPreferences
import dev.alessiodam.kova.state.Preferences
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Choices
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.avatarShape
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

private class Sample(val userId: String, val name: String, val time: LocalTime, val text: String)

private val Samples = listOf(
    Sample("@maya:example.org", "Maya", LocalTime.of(14, 5), "Did you see the photos from the trip?"),
    Sample("@leo:example.org", "Leo", LocalTime.of(14, 7), "Yes! The one at the lake is my favorite."),
)

@Composable
fun LookScreen(preferences: Preferences, onDone: () -> Unit) {
    val now = preferences.now
    val choose = { change: (Choices) -> Choices -> preferences.change(change) }
    CompositionLocalProvider(LocalPreferences provides preferences) {
        FirstRunPage(
            buttons = {
                Button("Start using Kova", onDone, Modifier.fillMaxWidth(), kind = ButtonKind.Primary)
            },
        ) {
            Text(
                "How should Kova look?",
                Modifier.semantics { heading() },
                style = LocalType.current.page,
            )
            Text(
                "Pick what feels right. The preview changes as you choose, and you can change all of it later in the settings under Appearance.",
                color = Palette.TextSecondary,
            )
            Preview(now)
            Option("Messages", listOf("Comfortable", "Compact"), if (now.compact) 1 else 0) { index ->
                choose { it.copy(compact = index == 1) }
            }
            Option("Profile pictures", listOf("Rounded squares", "Circles"), if (now.roundAvatars) 1 else 0) { index ->
                choose { it.copy(roundAvatars = index == 1) }
            }
            Option("Clock", listOf("2:05 PM", "14:05"), if (now.clock24h) 1 else 0) { index ->
                choose { it.copy(clock24h = index == 1) }
            }
        }
    }
}

@Composable
private fun Preview(look: Choices) {
    val zone = ZoneId.systemDefault()
    val clock = Clock(zone, look.clock24h)
    val today = LocalDate.now(zone)
    Column(
        Modifier
            .fillMaxWidth()
            .background(Palette.Surface, Shapes.Panel)
            .padding(Sizes.Padding),
        verticalArrangement = Arrangement.spacedBy(groupGap(look)),
    ) {
        Samples.forEach { sample ->
            val color = Palette.sender(sample.userId)
            Row(horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding)) {
                if (look.showAvatars) {
                    Box(
                        Modifier
                            .size(Sizes.AvatarTimeline)
                            .background(color, avatarShape()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Line(sample.name.take(1), style = LocalType.current.strong, color = Palette.OnAccent)
                    }
                }
                Column(Modifier.weight(1f)) {
                    SenderLine(sample.name, clock.time(today.atTime(sample.time).atZone(zone)), color)
                    Text(sample.text)
                }
            }
        }
    }
}

@Composable
private fun Option(label: String, labels: List<String>, selected: Int, onSelect: (Int) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
        Text(label, color = Palette.TextSecondary)
        Choices(labels, selected, onSelect = onSelect)
    }
}
