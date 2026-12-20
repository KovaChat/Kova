import KovaCore
import SwiftUI

struct PersonalFiles: Equatable {
    let data: PersonalData
    let count: Int

    init?(_ found: [PersonalData?]) {
        let found = found.compactMap(\.self)
        guard let first = found.first else { return nil }
        count = found.count
        data = found.dropFirst().reduce(first) { all, next in
            PersonalData(
                location: all.location || next.location,
                identity: all.identity || next.identity,
                removable: all.removable && next.removable
            )
        }
    }

    var kind: String { data.location ? "location data" : "personal data" }

    var title: String { count > 1 ? "These files contain \(kind)" : "This file contains \(kind)" }

    func hint(directly: Bool) -> String {
        let text = switch (data.location, directly, count > 1) {
        case (true, false, false): "Everybody in the room can find out where it was taken."
        case (true, false, true): "Everybody in the room can find out where they were taken."
        case (true, true, false): "Whoever gets it can find out where it was taken."
        case (true, true, true): "Whoever gets them can find out where they were taken."
        case (false, _, false): "It holds a name or a serial number that can lead back to you."
        case (false, _, true): "They hold a name or a serial number that can lead back to you."
        }
        return data.removable ? text : "\(text) Kova can't remove it."
    }
}

struct PersonalQuestion {
    let files: PersonalFiles
    let directly: Bool
    let onAnswer: (PersonalDataChoice) -> Void
}

func examine(_ file: URL) async -> PersonalData? {
    await Task.detached(priority: .userInitiated) { personalData(source: .path(value: file.path)) }.value
}

struct PersonalSheet: View {
    let state: AppState
    let question: PersonalQuestion
    let onClosed: () -> Void

    var body: some View {
        let files = question.files
        Sheet(title: files.title, onClosed: onClosed) { sheet in
            VStack(alignment: .leading, spacing: Sizes.gap) {
                KovaText(files.hint(directly: question.directly), style: .label)
                    .padding(.bottom, Sizes.gap)
                if files.data.removable {
                    KovaButton("Remove \(files.kind)", kind: .primary, wide: true) {
                        sheet.close { question.onAnswer(.remove) }
                    }
                    KovaButton("Always remove \(files.kind)", wide: true) {
                        sheet.close {
                            state.preferences.change { $0.alwaysRemovesLocation = true }
                            question.onAnswer(.remove)
                        }
                    }
                }
                KovaButton("Keep \(files.kind)", wide: true) { sheet.close { question.onAnswer(.keep) } }
            }
            .padding(Sizes.gap)
        }
    }
}

extension AppState {
    func decide(
        _ files: PersonalFiles?, directly: Bool = false, send: @escaping (PersonalDataChoice?) -> Void
    ) {
        if let files, !(files.data.removable && preferences.now.alwaysRemovesLocation) {
            show(.personalData(PersonalQuestion(files: files, directly: directly, onAnswer: send)))
        } else {
            send(files == nil ? nil : .remove)
        }
    }

    func sendDirectly(_ file: URL, to userId: String) {
        let sender = people.userId
        Task {
            let accessed = file.startAccessingSecurityScopedResource()
            let found = await examine(file)
            if accessed { file.stopAccessingSecurityScopedResource() }
            guard people.userId == sender else { return }
            decide(PersonalFiles([found]), directly: true) { [transfers] in
                transfers.send(file, to: userId, personalData: $0)
            }
        }
    }

    // An upload goes to the open room, so an answer that comes after leaving it sends nothing.
    func decide(_ files: PersonalFiles?, in composer: ComposerModel, send: @escaping (PersonalDataChoice?) -> Void) {
        decide(files) { [weak self, weak composer] choice in
            guard let chat = self?.chat, chat.room.may(\.sendMessages), let composer,
                  composer === chat.main.composer || composer === chat.side?.conversation?.composer
            else { return }
            send(choice)
        }
    }
}
