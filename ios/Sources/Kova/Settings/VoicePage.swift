import KovaCore
import SwiftUI

private let loudest = 200.0

struct VoicePage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        let now = state.preferences.now
        let apply = { state.call.apply(state.preferences.now) }
        SettingsPage(
            "Voice and video",
            hint: "Your phone picks the microphone and the speaker. You can switch the sound output during a call.",
            onBack: back
        ) {
            SettingsGroup("Volume") {
                Volume(title: "Input volume", level: now.inputVolume, onSettled: apply) { level in
                    state.preferences.change { $0.inputVolume = level }
                }
                Volume(title: "Output volume", level: now.outputVolume, onSettled: apply) { level in
                    state.preferences.change { $0.outputVolume = level }
                }
            }
            SettingsGroup("Sound") {
                SwitchRow(
                    "Noise suppression",
                    on: now.noiseSuppression,
                    detail: "Takes background noise out of your microphone in calls."
                ) { on in
                    state.preferences.change { $0.noiseSuppression = on }
                    apply()
                }
            }
        }
    }
}

struct Volume: View {
    let title: String
    let level: Int
    let onSettled: () -> Void
    let onChange: (Int) -> Void

    var body: some View {
        ListRow(title, trailing: {
            Line("\(level)%", style: .label, color: Palette.muted)
        })
        KovaSlider(value: Double(level) / loudest, label: title, onSettled: onSettled) {
            onChange(Int(($0 * loudest).rounded()))
        }
        .padding(.horizontal, Sizes.fieldPadding)
    }
}
