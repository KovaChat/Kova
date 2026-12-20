import KovaCore
import SwiftUI

private let minAnswers = 2
private let maxAnswers = 20
let createPoll = "Start a poll"

struct PollSheet: View {
    let composer: ComposerModel
    let question: String
    let edited: (id: MessageId, poll: Poll)?
    let onClosed: () -> Void

    var body: some View {
        Sheet(title: edited == nil ? "New poll" : "Editing poll", onClosed: onClosed) { sheet in
            PollForm(composer: composer, question: question, edited: edited) { sheet.close() }
        }
    }
}

struct PollForm: View {
    let composer: ComposerModel
    var question = ""
    var edited: (id: MessageId, poll: Poll)?
    let onDone: () -> Void
    @State private var asked = ""
    @State private var answers: [String] = []
    @State private var several = false
    @State private var hidden = false
    @State private var ready = false

    private var filled: [String] {
        answers.map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
    }

    var body: some View {
        let text = asked.trimmingCharacters(in: .whitespacesAndNewlines)
        SheetForm(
            edited == nil ? "Create poll" : "Save",
            hint: edited == nil
                ? nil
                : "Votes that are already in can get lost when you change the answers.",
            enabled: !text.isEmpty && filled.count >= minAnswers,
            onAccept: {
                if let edited {
                    composer.poll(.edit(id: edited.id, question: text, answers: filled))
                } else {
                    let choices = several ? UInt32(filled.count) : 1
                    composer.poll(.create(question: text, answers: filled, maxChoices: choices, hiddenUntilEnd: hidden))
                }
                onDone()
            }
        ) {
            Field(text: $asked, "What do you want to ask?", focused: true)
            VStack(spacing: Sizes.gap) {
                ForEach(answers.indices, id: \.self) { index in
                    Field(text: answer(index), index < minAnswers ? "An answer" : "Another answer, if you want one", trailing: {
                        if answers.count > minAnswers, !(answers[safe: index] ?? "").isEmpty {
                            IconButton(Icons.close, "Remove answer \(index + 1)") { remove(index) }
                        }
                    })
                }
            }
            if edited == nil {
                SwitchRow("Several answers", on: several) { several = $0 }
                SwitchRow("Hide results until it ends", on: hidden) { hidden = $0 }
            }
        }
        .onAppear {
            guard !ready else { return }
            ready = true
            asked = edited?.poll.question ?? question
            answers = edited?.poll.answers.map(\.text) ?? Array(repeating: "", count: minAnswers)
            grow()
        }
    }

    private func answer(_ index: Int) -> Binding<String> {
        Binding {
            answers[safe: index] ?? ""
        } set: { text in
            guard index < answers.count else { return }
            answers[index] = text
            grow()
        }
    }

    private func remove(_ index: Int) {
        guard index < answers.count else { return }
        answers.remove(at: index)
        grow()
    }

    private func grow() {
        if answers.count < maxAnswers, answers.last?.isEmpty == false { answers.append("") }
    }
}

extension Array {
    subscript(safe index: Int) -> Element? { indices.contains(index) ? self[index] : nil }
}
