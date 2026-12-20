import KovaCore
import SwiftUI

private let emojiSize: CGFloat = 26

struct SoundSymbol: View {
    let emoji: String?
    let fallback: Icon
    var size = emojiSize

    var body: some View {
        Group {
            if let emoji, emoji.hasPrefix("mxc://") {
                Emoticon(media: MediaRef(key: emoji, encryption: nil, hidden: false), alt: "Emoji", size: size)
            } else if let emoji {
                Text(verbatim: emoji.withColorCross).font(.system(size: size)).lineLimit(1).fixedSize()
            } else {
                Glyph(fallback)
            }
        }
        .frame(height: size * 1.25)
    }
}

struct SoundEditorView: View {
    let state: AppState
    let editor: SoundEditor

    var body: some View {
        let sounds = state.call.sounds
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                IconButton(Icons.chevronLeft, "Back to the soundboard") { leave() }
                Line(editor.sound == nil ? "New sound" : "Edit sound", style: .title)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityAddTraits(.isHeader)
                KovaButton(editor.saving ? "Saving" : "Save", kind: .primary, enabled: editor.savable) {
                    UIApplication.shared.hideKeyboard()
                    sounds.save()
                }
            }
            .padding(.horizontal, Sizes.gap / 2)
            .padding(.vertical, Sizes.gap / 2)
            ScrollView {
                VStack(alignment: .leading, spacing: Sizes.gap) {
                    if editor.ready { fields(sounds) } else { waiting }
                }
                .padding(.vertical, Sizes.gap)
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollDismissesKeyboard(.interactively)
        }
    }

    private var waiting: some View {
        VStack(alignment: .leading, spacing: Sizes.gap) {
            Spinner()
            KovaText("Opening the file", style: .label)
        }
        .padding(Sizes.padding)
    }

    @ViewBuilder private func fields(_ sounds: SoundsModel) -> some View {
        let playing = sounds.previewSince != nil
        if let cut = editor.cut {
            let change = { (next: SoundCut) in
                guard next != editor.cut else { return }
                sounds.stopPreview()
                editor.cut = next
            }
            if cut.windowed { SoundOverview(peaks: editor.peaks, cut: cut, onChange: change) }
            SoundWaveform(peaks: editor.peaks, cut: cut, playingSince: sounds.previewSince, onChange: change)
        }
        HStack(spacing: Sizes.gap) {
            IconButton(playing ? Icons.pause : Icons.play, playing ? "Stop" : "Play", color: Palette.text) {
                sounds.togglePreview()
            }
            KovaText("Only you hear this.", style: .label).frame(maxWidth: .infinity, alignment: .leading)
            if let cut = editor.cut {
                Line(soundLength(cut.length), style: .label.with(color: Palette.text)).monospacedDigit()
            }
        }
        .padding(.horizontal, Sizes.padding)
        HStack(spacing: Sizes.gap) {
            SoundSymbol(emoji: editor.emoji, fallback: Icons.emoji)
                .frame(minWidth: Sizes.row, minHeight: Sizes.row)
                .background(Palette.field, in: Shapes.small)
                .pressable(action: pickEmoji)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(editor.emoji == nil ? "Choose an emoji" : "Change the emoji")
                .accessibilityAddTraits(.isButton)
                .accessibilityAction { pickEmoji() }
            Field(text: Binding(get: { editor.name }, set: { editor.name = $0 }), "Name")
        }
        .padding(.horizontal, Sizes.padding)
    }

    private func pickEmoji() {
        let editor = editor
        if state.chat == nil, let call = state.call.state { state.emoji.setRoom(call.roomId) }
        state.show(
            .picker(
                PickerTarget(
                    emoji: { editor.emoji = $0.key },
                    onRemove: editor.emoji == nil ? nil : { editor.emoji = nil }
                )
            )
        )
    }

    private func leave() {
        UIApplication.shared.hideKeyboard()
        state.call.sounds.close()
    }
}
