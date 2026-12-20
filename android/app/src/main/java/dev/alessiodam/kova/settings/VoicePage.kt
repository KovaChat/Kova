package dev.alessiodam.kova.settings

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Line
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Slider
import dev.alessiodam.kova.ui.SwitchRow
import kotlin.math.roundToInt

private const val LOUDEST = 200f

@Composable
fun VoicePage(state: AppState, back: () -> Unit) = SettingsPage(
    "Voice and video",
    "Your phone picks the microphone and the speaker. You can switch the sound output during a call.",
    back,
) {
    val now = state.preferences.now
    val apply = { state.call.apply(state.preferences.now) }
    Group("Volume") {
        Volume("Input volume", now.inputVolume, apply) { level ->
            state.preferences.change { it.copy(inputVolume = level) }
        }
        Volume("Output volume", now.outputVolume, apply) { level ->
            state.preferences.change { it.copy(outputVolume = level) }
        }
    }
    Group("Microphone") {
        SwitchRow(
            "Noise suppression",
            now.noiseSuppression,
            { on ->
                state.preferences.change { it.copy(noiseSuppression = on) }
                apply()
            },
            detail = "Takes background noise out of your microphone in calls.",
        )
    }
}

@Composable
internal fun Volume(title: String, level: Int, onSettled: () -> Unit, onChange: (Int) -> Unit) {
    ListRow(title) {
        Line("$level%", style = LocalType.current.label, color = Palette.Muted)
    }
    Slider(
        level / LOUDEST,
        title,
        { onChange((it * LOUDEST).roundToInt()) },
        Modifier.padding(horizontal = Sizes.FieldPadding),
        onSettled,
    )
}
