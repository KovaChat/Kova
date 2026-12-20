import KovaCore
import SwiftUI

private let mostBytes = 64 * 1024 * 1024
private let tooLarge = "Pick a file of at most 64 MB."
private let unreadable = "Couldn't read that file."

@MainActor @Observable
final class SoundEditor {
    let place: SoundPlace
    let sound: Sound?
    var name: String
    var emoji: String?
    var cut: SoundCut?
    fileprivate(set) var peaks: [Float] = []
    fileprivate(set) var saving = false

    fileprivate init(_ place: SoundPlace, _ sound: Sound?) {
        self.place = place
        self.sound = sound
        name = sound?.name ?? ""
        emoji = sound?.emoji
    }

    var ready: Bool { sound != nil || cut != nil }
    var savable: Bool { ready && !saving && !name.trimmed.isEmpty }
}

@MainActor @Observable
final class SoundsModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private var roomId: String?
    @ObservationIgnored private var opening: [(path: String, editor: SoundEditor)] = []
    private(set) var board: Soundboard?
    private(set) var shown = false
    private(set) var editor: SoundEditor?
    private(set) var previewSince: Date?

    init(_ client: Client) { self.client = client }

    func callChanged(_ roomId: String?) {
        close()
        self.roomId = roomId
        board = nil
        shown = false
        previewSince = nil
    }

    func load() {
        if let roomId { client.sounds(command: .load(value: roomId)) }
    }

    func handle(_ event: SoundEvent) {
        switch event {
        case .board(let value): if value.roomId == roomId { board = value }
        case .opened(let draft): opened(draft)
        case .previewing(let playing): previewSince = playing ? Date() : nil
        case .saved(let done):
            guard let editor, editor.saving else { return }
            editor.saving = false
            if done { close() }
        }
    }

    func show(_ next: Bool) {
        shown = next
        if !next { stopPreview() }
    }

    func place(_ pack: SoundPack) -> SoundPlace? {
        roomId.map { SoundPlace(roomId: $0, packRoomId: pack.roomId, stateKey: pack.stateKey) }
    }

    var newPlace: SoundPlace? {
        guard let board, board.canAdd,
              !board.packs.contains(where: { $0.canEdit && $0.roomId == board.roomId })
        else { return nil }
        return SoundPlace(roomId: board.roomId, packRoomId: board.roomId, stateKey: "")
    }

    func edit(_ sound: Sound, in pack: SoundPack) {
        guard let place = place(pack) else { return }
        shown = true
        editor = SoundEditor(place, sound)
    }

    func add(_ file: URL, to place: SoundPlace) async -> String? {
        let started = SoundEditor(place, nil)
        editor = started
        let size = await sizeOf(file)
        let path = size > mostBytes ? nil : await copyForUpload(file)
        guard let path else {
            if editor === started { editor = nil }
            return size > mostBytes ? tooLarge : unreadable
        }
        guard editor === started else {
            try? FileManager.default.removeItem(atPath: path)
            return nil
        }
        opening.append((path, started))
        client.sounds(command: .open(value: .path(value: path)))
        return nil
    }

    func togglePreview() {
        guard let editor else { return }
        if previewSince != nil {
            stopPreview()
        } else if let cut = editor.cut {
            client.sounds(command: .preview(startMs: UInt64(cut.start), endMs: UInt64(cut.end)))
        } else if let sound = editor.sound {
            client.sounds(command: .previewSound(value: sound))
        }
    }

    func stopPreview() {
        if previewSince != nil { client.sounds(command: .stopPreview) }
    }

    func save() {
        guard let editor, editor.savable else { return }
        stopPreview()
        let name = editor.name.trimmed
        if let sound = editor.sound {
            editor.saving = true
            client.sounds(
                command: .edit(place: editor.place, shortcode: sound.shortcode, name: name, emoji: editor.emoji)
            )
        } else if let cut = editor.cut {
            editor.saving = true
            client.sounds(
                command: .save(
                    place: editor.place, name: name, emoji: editor.emoji,
                    startMs: UInt64(cut.start), endMs: UInt64(cut.end)
                )
            )
        }
    }

    func close() {
        guard let editor else { return }
        stopPreview()
        if editor.sound == nil { client.sounds(command: .close) }
        self.editor = nil
    }

    private func opened(_ draft: SoundDraft?) {
        guard !opening.isEmpty else { return }
        let (path, owner) = opening.removeFirst()
        try? FileManager.default.removeItem(atPath: path)
        guard let editor, editor === owner else {
            if opening.isEmpty { client.sounds(command: .close) }
            return
        }
        guard let draft else {
            self.editor = nil
            return
        }
        if editor.name.isEmpty { editor.name = draft.name }
        editor.peaks = draft.peaks
        editor.cut = SoundCut(duration: draft.durationMs)
    }
}

private func sizeOf(_ file: URL) async -> Int {
    await Task.detached {
        let scoped = file.startAccessingSecurityScopedResource()
        defer { if scoped { file.stopAccessingSecurityScopedResource() } }
        return (try? file.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0
    }.value
}
