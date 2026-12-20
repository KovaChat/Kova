import KovaCore
import SwiftUI

struct ComposerTask {
    let icon: Icon
    let title: String
    let text: String
}

struct Composer: View {
    let composer: ComposerModel
    let placeholder: String
    let task: ComposerTask?
    let onAdd: () -> Void
    let onEmoji: () -> Void
    let onRecord: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            if let task { TaskLine(task: task) { composer.cancelTask() }.transition(.identity) }
            if !composer.files.files.isEmpty { PendingStrip(files: composer.files) }
            HStack(alignment: .bottom, spacing: 0) {
                IconButton(Icons.add, "Add", onClick: onAdd)
                ComposerField(composer: composer, placeholder: placeholder) { composer.files.add($0) }
                IconButton(Icons.emoji, "Emoji, GIFs and stickers", onClick: onEmoji)
                if composer.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && composer.files.files.isEmpty {
                    IconButton(Icons.microphone, "Voice message", onClick: onRecord)
                } else {
                    IconButton(Icons.send, "Send", color: Palette.textBright, enabled: composer.files.ready) {
                        composer.send()
                    }
                }
            }
            .transaction(value: composer.taskChanges) { $0.animation = nil }
        }
        .background(Palette.field, in: Shapes.panel)
        .clipShape(Shapes.panel)
        .padding(.horizontal, Sizes.gap)
        .padding(.bottom, Sizes.gap)
    }
}

private struct TaskLine: View {
    let task: ComposerTask
    let onCancel: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            Glyph(task.icon, size: Sizes.avatarSmall)
            VStack(alignment: .leading, spacing: 0) {
                Line(task.title, style: .label, color: Palette.text)
                if !task.text.isEmpty { Line(task.text, style: .small) }
            }
            .padding(.horizontal, Sizes.fieldPadding)
            .frame(maxWidth: .infinity, alignment: .leading)
            IconButton(Icons.close, "Cancel", onClick: onCancel)
        }
        .padding(.leading, Sizes.fieldPadding)
    }
}
