import KovaCore
import SwiftUI

private let reactionSize: CGFloat = 24
private let tall: CGFloat = 0.8

struct ReactionsSheet: View {
    let state: AppState
    let message: Message
    let onClosed: () -> Void

    var body: some View {
        let people = state.people
        let members = state.chat?.members
        Sheet(title: "Reactions", onClosed: onClosed) { sheet in
            ForEach(message.reactions, id: \.key) { reaction in
                HStack(spacing: Sizes.gap) {
                    if reaction.media?.hidden == true {
                        Glyph(Icons.image, size: reactionSize, label: "Picture")
                    } else if let media = reaction.media {
                        Emoticon(media: media, alt: "emoji", size: reactionSize)
                    } else {
                        KovaText(reaction.key, style: .title)
                    }
                    KovaText("\(reaction.count)", color: Palette.textSecondary)
                }
                .padding(.horizontal, Sizes.fieldPadding)
                .padding(.vertical, Sizes.gap)
                ForEach(reaction.senders, id: \.self) { userId in
                    let member = members?.find(userId)
                    let name = people.name(userId, member?.name ?? localPart(userId))
                    ListRow(userId == people.userId ? "You" : name, onClick: {
                        sheet.close { state.openProfile(userId, name, nil) }
                    }, leading: {
                        Avatar(userId, member?.avatar, size: Sizes.avatarList)
                    })
                }
            }
        }
    }
}

struct ReadersSheet: View {
    let state: AppState
    let users: [String]
    let onClosed: () -> Void

    var body: some View {
        let people = state.people
        let members = state.chat?.members
        Sheet(title: "Read by", onClosed: onClosed) { sheet in
            if users.isEmpty { Note("Nobody has read this yet.") }
            ForEach(users, id: \.self) { userId in
                let member = members?.find(userId)
                let name = people.name(userId, member?.name ?? localPart(userId))
                ListRow(name, onClick: { sheet.close { state.openProfile(userId, name, nil) } }, leading: {
                    Avatar(userId, member?.avatar, size: Sizes.avatarList)
                })
            }
        }
    }
}

struct SourceSheet: View {
    let state: AppState
    let onClosed: () -> Void

    var body: some View {
        Sheet(title: "Message source", onClosed: onClosed) { sheet in
            Note("The event as your homeserver sent it, after decryption.")
            if let json = state.source {
                ScrollView(.horizontal) {
                    Text(verbatim: json).type(.code).textSelection(.enabled).padding(Sizes.fieldPadding)
                }
                KovaButton("Copy") { sheet.close { state.copy(json) } }.padding(Sizes.fieldPadding)
            } else {
                Spinner().padding(Sizes.padding)
            }
        }
    }
}

struct RoomPickerSheet: View {
    let state: AppState
    let title: String
    let onPick: (RoomSummary) -> Void
    let onClosed: () -> Void
    @State private var wanted = ""

    var body: some View {
        let people = state.people
        let text = wanted.trimmingCharacters(in: .whitespacesAndNewlines)
        let found = state.rooms.all
            .filter { !$0.isSpace && !$0.invited && !$0.knocked && $0.writable }
            .map { room in (room, room.directUser.map { people.name($0, room.name) } ?? room.name) }
            .filter { text.isEmpty || $0.1.localizedCaseInsensitiveContains(text) }
        Sheet(title: title, scrolls: false, onClosed: onClosed) { sheet in
            VStack(spacing: Sizes.gap) {
                Field(text: $wanted, "Find a room or person", keyboard: .search, icon: Icons.search)
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(found, id: \.0.id) { room, name in
                            ListRow(name, onClick: { sheet.close { onPick(room) } }, leading: {
                                if room.isDirect {
                                    Avatar(room.directUser ?? room.id, room.avatar, size: Sizes.avatarList)
                                } else {
                                    Glyph(Icons.channel)
                                }
                            })
                        }
                    }
                }
            }
            .containerRelativeFrame(.vertical) { length, _ in length * tall }
        }
    }
}

struct ChatMenu: View {
    let state: AppState
    let chat: ChatModel
    let onClosed: () -> Void
    @State private var notifying = false
    @State private var previewing = false

    var body: some View {
        let room = chat.room
        let inside = notifying || previewing
        Sheet(
            title: notifying ? "Notifications" : previewing ? picturesAndVideos : room.name,
            onBack: inside ? { (notifying, previewing) = (false, false) } : nil,
            onClosed: onClosed
        ) { sheet in
            if notifying {
                NotifyRows(state: state, id: room.id, space: false, sheet: sheet)
            } else if previewing {
                PreviewRows(state: state, id: room.id, sheet: sheet)
            } else {
                choices(room, sheet)
            }
        }
    }

    private func choices(_ room: RoomSummary, _ sheet: SheetScope) -> some View {
        Group {
            MenuRow(Icons.search, "Search") { sheet.close { state.openSearch(chat) } }
            MenuRow(Icons.thread, "Threads") { sheet.close { chat.show(.threads) } }
            MenuRow(Icons.pin, "Pinned messages") { sheet.close { chat.show(.pins) } }
            MenuRow(modeIcon(state.rules?.rooms[room.id]), "Notifications", opens: true) { notifying = true }
            MenuRow(Icons.image, picturesAndVideos, opens: true) { previewing = true }
            JumpToDateRow(state: state, roomId: room.id, sheet: sheet)
            if !room.isDirect, room.may(\.invite) {
                MenuRow(Icons.accountPlus, "Invite people") { sheet.close { state.page = .invite(id: room.id) } }
            }
            MenuRow(Icons.settings, "Room settings") { sheet.close { state.page = .roomSettings(id: room.id) } }
        }
    }
}

struct ReasonPrompt: View {
    let state: AppState
    let ask: Ask
    let onClosed: () -> Void
    @State private var input = ""

    private var words: (title: String, accept: String, hint: String) {
        switch ask {
        case .delete:
            ("Delete this message?", "Delete", "It is deleted for everyone, and this can't be undone.")
        case .report(_, let name):
            ("Report \(name)?", "Report", "The report goes to the admins of your homeserver, with the reason you give.")
        case .moderate(_, _, let name, let moderation):
            moderation == .ban
                ? ("Ban \(name)?", "Ban", "They can't join again until someone unbans them.")
                : ("Remove \(name)?", "Remove", "They can join again if the room is open to them or someone invites them.")
        }
    }

    var body: some View {
        let reason = input.trimmingCharacters(in: .whitespacesAndNewlines)
        let needed: Bool = if case .report = ask { true } else { false }
        let accept = {
            guard !reason.isEmpty || !needed else { return }
            let optional = reason.isEmpty ? nil : reason
            switch ask {
            case .delete(let id): state.client.redact(id: id, reason: optional)
            case .report(let target, _): state.client.room(command: .report(target: target, reason: reason))
            case .moderate(let roomId, let userId, _, let moderation):
                state.client.server(command: .moderate(roomId: roomId, userId: userId, moderation: moderation, reason: optional))
            }
            onClosed()
        }
        let field = Field(
            text: $input, needed ? "What is wrong?" : "Reason, if you want to give one", focused: true, onDone: accept
        )
        if needed {
            Sheet(title: words.title, onClosed: onClosed) { _ in
                SheetForm(words.accept, hint: words.hint, danger: true, enabled: !reason.isEmpty, onAccept: accept) { field }
            }
        } else {
            ask(accept) { field }
        }
    }

    private func ask(_ accept: @escaping () -> Void, @ViewBuilder field: @escaping () -> some View) -> some View {
        Prompt(
            words.title,
            accept: words.accept,
            hint: words.hint,
            danger: true,
            onAccept: accept,
            onClose: onClosed,
            content: field
        )
    }
}

@MainActor @Observable
final class PeekModel {
    @ObservationIgnored private let client: Client
    @ObservationIgnored private let failed: (Problem) -> Void
    let roomId: String
    private(set) var messages: [Message] = []
    private(set) var loading = false
    private(set) var older: String?

    init(_ client: Client, roomId: String, failed: @escaping (Problem) -> Void) {
        self.client = client
        self.roomId = roomId
        self.failed = failed
    }

    func load() {
        guard !loading else { return }
        loading = true
        client.room(command: .peek(roomId: roomId, from: older))
    }

    func handle(_ answer: PeekAnswer) {
        loading = false
        switch answer {
        case .loaded(let page):
            messages = (page.messages + messages).sorted { $0.timestampMs < $1.timestampMs }
            older = page.older
        case .failed(let problem): failed(problem)
        }
    }
}

struct PeekSheet: View {
    let state: AppState
    let name: String
    let model: PeekModel
    let onClosed: () -> Void

    var body: some View {
        Sheet(title: name, onClosed: onClosed) { _ in
            Note("The latest messages. You can read them without joining.")
            if model.older != nil && !model.loading {
                KovaButton("Older messages", kind: .quiet) { model.load() }
            }
            if model.loading {
                Spinner().padding(Sizes.padding)
            } else if model.messages.isEmpty {
                Note("There are no messages to show.")
            }
            ForEach(model.messages, id: \.id.value) { message in
                VStack(alignment: .leading, spacing: 0) {
                    HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
                        Line(state.people.name(message.senderId, message.senderName), style: .strong, color: Palette.sender(message.senderId))
                        Line(state.clock.moment(message.timestampMs), style: .small)
                    }
                    KovaText(previewText(message))
                }
                .padding(.horizontal, Sizes.fieldPadding)
                .padding(.vertical, Sizes.gap / 2)
            }
        }
        .task { model.load() }
    }
}
