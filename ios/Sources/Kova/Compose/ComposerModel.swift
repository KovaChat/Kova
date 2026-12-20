import KovaCore
import SwiftUI

private let voiceName = "voice-message.m4a"

typealias Decide = (PersonalFiles?, ComposerModel, _ send: @escaping (PersonalDataChoice?) -> Void) -> Void

@MainActor @Observable
final class ComposerModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let roomId: String
    @ObservationIgnored private let rootId: String?
    @ObservationIgnored private let completer: Completer
    @ObservationIgnored private let run: (CommandAction, ComposerModel) -> String?
    @ObservationIgnored private let decide: Decide
    @ObservationIgnored private var saved = Draft(text: "", target: .new)
    @ObservationIgnored private var mentions: [Mention] = []
    @ObservationIgnored private var typing = false
    @ObservationIgnored private var completing: Task<Void, Never>?
    @ObservationIgnored private var storing: Task<Void, Never>?
    private(set) var text = ""
    var selection = NSRange(location: 0, length: 0)
    private(set) var revision = 0
    let files: PendingFiles
    private(set) var target = DraftTarget.new
    private(set) var sent = 0
    private(set) var taskChanges = 0
    private(set) var focusRequests = 0
    var recorder: VoiceRecorder?
    private(set) var completion: Completion?
    private(set) var error: String?

    init(
        _ client: Client,
        _ toasts: Toasts,
        roomId: String,
        rootId: String?,
        completer: Completer,
        run: @escaping (CommandAction, ComposerModel) -> String?,
        decide: @escaping Decide
    ) {
        self.client = client
        self.roomId = roomId
        self.rootId = rootId
        self.completer = completer
        self.run = run
        self.decide = decide
        files = PendingFiles { toasts.error($0) }
    }

    func typed(_ text: String, _ selection: NSRange) {
        let changed = text != self.text
        self.text = text
        self.selection = selection
        if changed {
            textChanged()
            storing?.cancel()
            storing = Task {
                try? await Task.sleep(for: .seconds(1))
                if !Task.isCancelled { storeDraft() }
            }
        }
        completing?.cancel()
        completing = Task { await complete() }
    }

    func reply(_ id: MessageId) { turn(to: .reply(value: id)) }

    func edit(_ id: MessageId, _ body: String) {
        turn(to: .edit(value: id))
        replaceAll(body)
    }

    func cancelTask() {
        if case .edit = target { replaceAll("") }
        turn(to: .new)
    }

    func send() {
        let body = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if case .edit(let id) = target {
            guard !body.isEmpty else { return }
            client.edit(id: id, body: expanded(body), mentions: takeMentions())
            finish()
        } else if files.ready {
            decide(files.personal, self) { [weak self] choice in
                if let self, compose(body, choice) { finish() }
            }
        }
    }

    private func finish() {
        replaceAll("")
        turn(to: .new)
        textChanged()
        storeDraft()
    }

    func discardVoice() {
        recorder?.discard()
        recorder = nil
    }

    func sendVoice() {
        let clip = recorder?.finish()
        recorder = nil
        guard let clip else {
            error = "The recording is empty."
            return
        }
        upload(.data(bytes: clip.audio, name: voiceName), nil, caption: nil, details: clip.details)
        sent += 1
    }

    func focus() { focusRequests += 1 }

    func insert(_ words: String) { replace(selection, with: words) }

    func sticker(_ sticker: Sticker) {
        if rootId == nil {
            client.sendSticker(sticker: sticker)
        } else {
            client.thread(command: .sendSticker(value: sticker))
        }
        sent += 1
    }

    func sentElsewhere() { sent += 1 }

    func poll(_ command: PollCommand) {
        if rootId == nil { client.poll(command: command) } else { client.thread(command: .poll(value: command)) }
    }

    func share(_ place: MapPlace, _ name: String) {
        if rootId == nil {
            client.message(command: .shareLocation(place: place, text: name))
        } else {
            client.thread(command: .shareLocation(place: place, text: name))
        }
    }

    func sendText(_ body: String) {
        if case .reply(let id) = target { post(body, replyTo: id) } else { post(body, replyTo: nil) }
    }

    func accept(_ item: CompletionItem) {
        guard let units = completion?.units else { return }
        if case .person(let suggestion) = item { mentions.append(suggestion.mention) }
        replaceBefore(units, item.insert)
        completion = nil
    }

    func mention(_ mention: Mention) {
        mentions.append(mention)
        insert(mentionText(mention: mention) + " ")
    }

    func draftLoaded(_ draft: Draft) {
        let untouched = currentDraft == saved && (!text.isEmpty || target == .new)
        guard untouched, draft != saved else { return }
        replaceAll(draft.text)
        target = draft.target
        saved = draft
    }

    func storeDraft() {
        let draft = currentDraft
        guard draft != saved else { return }
        saved = draft
        client.saveDraft(roomId: roomId, threadId: rootId, draft: draft)
    }

    private var currentDraft: Draft { Draft(text: text, target: text.isEmpty ? .new : target) }

    private func turn(to next: DraftTarget) {
        if (target == .new) != (next == .new) { taskChanges += 1 }
        target = next
    }

    private func complete() async {
        error = nil
        guard selection.length == 0, selection.location <= (text as NSString).length else {
            completion = nil
            return
        }
        let before = (text as NSString).substring(to: selection.location)
        if let finished = finishedShortcode(before: before, tone: completer.tone) {
            replaceBefore(Int(finished.units), finished.text)
            completion = nil
            return
        }
        let found = await completer.complete(before, roomId: roomId)
        if !Task.isCancelled { completion = found }
    }

    private func compose(_ body: String, _ choice: PersonalDataChoice?) -> Bool {
        var replyTo: MessageId?
        if case .reply(let id) = target { replyTo = id }
        if !files.files.isEmpty { return sendNew(expanded(body), replyTo, choice) }
        switch parseCommand(body: expanded(body)) {
        case .message(let text): return sendNew(text, replyTo, choice)
        case .invalid(let hint):
            error = hint
            return false
        case .command(let action):
            error = run(action, self)
            return error == nil
        }
    }

    private func expanded(_ body: String) -> String {
        expandShortcodes(text: body, tone: completer.tone) ?? body
    }

    private func takeMentions() -> [Mention] {
        defer { mentions = [] }
        var seen: [Mention] = []
        for mention in mentions where !seen.contains(mention) { seen.append(mention) }
        return seen
    }

    private func sendNew(_ body: String, _ replyTo: MessageId?, _ choice: PersonalDataChoice?) -> Bool {
        guard files.ready, !(body.isEmpty && files.files.isEmpty) else { return false }
        let taken = files.take()
        let captioned = taken.count == 1 && replyTo == nil
        if !body.isEmpty && !captioned { post(body, replyTo: replyTo) }
        if taken.count > 1 {
            uploadTogether(taken.map { PickedFile(source: $0.0, details: $0.1) }, choice)
        } else if let (source, details) = taken.first {
            upload(source, choice, caption: captioned && !body.isEmpty ? body : nil, details: details)
        }
        sent += 1
        return true
    }

    private func uploadTogether(_ files: [PickedFile], _ choice: PersonalDataChoice?) {
        if rootId == nil {
            client.uploadFiles(files: files, personalData: choice)
        } else {
            client.thread(command: .uploadFiles(files: files, personalData: choice))
        }
    }

    private func upload(
        _ source: UploadSource, _ choice: PersonalDataChoice?, caption: String?, details: MediaDetails?
    ) {
        if rootId == nil {
            client.upload(source: source, personalData: choice, caption: caption, mentions: [], details: details)
        } else {
            client.thread(
                command: .upload(source: source, personalData: choice, caption: caption, mentions: [], details: details)
            )
        }
    }

    private func textChanged() {
        let writes = !text.isEmpty
        if !writes { mentions = [] }
        if rootId == nil, writes != typing {
            typing = writes
            client.typing(typing: writes)
        }
    }

    private func post(_ body: String, replyTo: MessageId?) {
        if rootId == nil {
            client.send(body: body, replyTo: replyTo, mentions: takeMentions())
        } else {
            client.thread(command: .send(body: body, replyTo: replyTo, mentions: takeMentions()))
        }
    }

    private func replaceBefore(_ units: Int, _ words: String) {
        let end = selection.location
        let start = max(end - units, 0)
        replace(NSRange(location: start, length: end - start), with: words)
    }

    private func replace(_ range: NSRange, with words: String) {
        let current = text as NSString
        let safe = NSIntersectionRange(range, NSRange(location: 0, length: current.length))
        let start = range.location <= current.length ? safe : NSRange(location: current.length, length: 0)
        text = current.replacingCharacters(in: start, with: words)
        selection = NSRange(location: start.location + (words as NSString).length, length: 0)
        revision += 1
        textChanged()
    }

    private func replaceAll(_ words: String) {
        text = words
        selection = NSRange(location: (words as NSString).length, length: 0)
        revision += 1
    }
}
