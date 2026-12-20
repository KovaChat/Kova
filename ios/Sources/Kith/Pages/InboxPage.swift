import KithCore
import SwiftUI

private let loadAhead = 6
private let textLines = 2
private let dotSize: CGFloat = 6
private let tabLine: CGFloat = 2
private let noMentions =
    "Nobody needs you right now. Mentions, replies to you and your keywords from all rooms show up here."
private let noMessages = "Nothing new yet. Messages that notify you show up here."

struct InboxScreen: View {
    let state: AppState
    let onBack: () -> Void

    var body: some View {
        let inbox = state.inbox
        let unread = unreadRooms
        VStack(spacing: 0) {
            Header("Inbox", background: Palette.surface, back: onBack, titleFills: false) {
                InboxTab(label: "Mentions", open: inbox.mentionsOnly) { inbox.open(mentions: true) }
                InboxTab(label: "All", open: !inbox.mentionsOnly) { inbox.open(mentions: false) }
                Spacer(minLength: 0)
                if !unread.isEmpty {
                    IconButton(Icons.checkAll, "Mark all as read") { inbox.markRead(unread) }
                }
            }
            InboxList(state: state, onBack: onBack).id(inbox.mentionsOnly)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Palette.surface.ignoresSafeArea())
        .onAppear { inbox.open() }
        .onDisappear { inbox.close() }
    }

    private var unreadRooms: Set<String> {
        let listed = state.inbox.entries.filter { !$0.read }.map(\.roomId)
        let others = state.rooms.all.filter { $0.unreadMessages > 0 || $0.unreadMentions > 0 || $0.markedUnread }
        return Set(listed + others.map(\.id))
    }
}

private struct InboxTab: View {
    let label: String
    let open: Bool
    let onOpen: () -> Void

    var body: some View {
        Line(label, color: open ? Palette.textBright : Palette.textSecondary)
            .padding(.horizontal, Sizes.gap)
            .frame(minHeight: Sizes.header)
            .overlay(alignment: .bottom) { if open { Palette.accent.frame(height: tabLine) } }
            .fixedSize(horizontal: true, vertical: false)
            .pressable { if !open { onOpen() } }
            .accessibilityAddTraits(open ? .isSelected : [])
    }
}

private struct InboxList: View {
    let state: AppState
    let onBack: () -> Void
    @State private var position = ScrollPosition(idType: String.self)
    @State private var atTop = true

    var body: some View {
        let inbox = state.inbox
        let entries = inbox.entries.filter { state.blocks.person($0.senderId) == nil }
        let rows = inboxRows(entries) { state.clock.day($0) }
        if rows.isEmpty, inbox.problem == nil {
            if inbox.loading {
                MessageSkeleton().frame(maxHeight: .infinity, alignment: .top)
            } else {
                KithText(inbox.mentionsOnly ? noMentions : noMessages, color: Palette.muted, align: .center)
                    .padding(Sizes.padding)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        } else {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(rows) { shown($0) }
                    end
                }
                .scrollTargetLayout()
                .padding(.horizontal, Sizes.gap)
                .padding(.bottom, Sizes.padding)
            }
            .scrollPosition($position, anchor: .top)
            .onScrollGeometryChange(for: Bool.self) {
                $0.contentOffset.y + $0.contentInsets.top <= 0.5
            } action: { _, top in
                atTop = top
            }
            .onChange(of: rows.map(\.id)) { _, _ in if atTop { position.scrollTo(edge: .top) } }
        }
    }

    @ViewBuilder private func shown(_ row: InboxRow) -> some View {
        switch row {
        case .day(let label): SectionLabel(label)
        case .room(_, let id, let name, let unread):
            RoomHeading(state: state, id: id, given: name, unread: unread)
        case .entry(let entry):
            InboxItem(state: state, entry: entry) { open(entry) }
                .onAppear { nearEnd(entry) }
        }
    }

    @ViewBuilder private var end: some View {
        let inbox = state.inbox
        if let problem = inbox.problem {
            HStack(spacing: Sizes.gap) {
                Note(problem, color: Palette.error).frame(maxWidth: .infinity, alignment: .leading)
                KithButton("Try again", kind: .quiet) { inbox.load() }
            }
        } else if inbox.loading {
            Note("Loading more")
        }
    }

    private func nearEnd(_ entry: InboxEntry) {
        let inbox = state.inbox
        if inbox.entries.suffix(loadAhead).contains(where: { $0.eventId == entry.eventId }) { inbox.loadMore() }
    }

    private func open(_ entry: InboxEntry) {
        onBack()
        if let thread = entry.threadId {
            state.openWhenJoined(entry.roomId)
            state.chatOf(entry.roomId)?.openThread(thread)
        } else {
            state.jumpTo(entry.roomId, entry.eventId)
        }
    }
}

private struct RoomHeading: View {
    let state: AppState
    let id: String
    let given: String
    let unread: Bool

    var body: some View {
        let room = state.rooms.room(id)
        let name = room?.directUser.map { state.people.name($0, room?.name ?? given) } ?? room?.name ?? given
        HStack(spacing: Sizes.gap) {
            HStack(spacing: Sizes.gap) {
                if let room, room.directUser != nil || room.avatar != nil {
                    Avatar(room.directUser ?? id, room.avatar, size: Sizes.avatarSmall, around: Palette.surface)
                } else {
                    Glyph(Icons.channel, size: Sizes.avatarSmall, color: Palette.muted)
                }
                HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
                    Line(name, style: .strong, color: Palette.textBright).layoutPriority(1)
                    if let space = state.rooms.spaces.first(where: { $0.rooms.contains(id) }) {
                        Line(space.name, style: .small)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)
            if unread {
                KithButton("Mark as read", kind: .quiet) { state.inbox.markRead([id]) }
                    .accessibilityLabel("Mark as read, \(name)")
            }
        }
        .padding(.leading, Sizes.gap)
        .frame(minHeight: Sizes.row)
    }
}

private struct InboxItem: View {
    let state: AppState
    let entry: InboxEntry
    let onOpen: () -> Void
    @Environment(\.dynamicTypeSize) private var textSize
    @ScaledMetric private var dotLine: CGFloat = 22

    var body: some View {
        let words = entry.reason.markedWords([state.rooms.view.own?.name, state.people.userId].compactMap(\.self))
        let nameShown = words.contains { !$0.isEmpty && entry.text.range(of: $0, options: .caseInsensitive) != nil }
        let note = entry.reason.note(nameShown: nameShown)
        let sender = state.people.name(entry.senderId, entry.senderName)
        let time = state.clock.time(entry.timestampMs)
        let text = Text(highlighted(entry.text, words))
            .type(.body, color: entry.read ? Palette.textSecondary : Palette.text)
            .lineLimit(textLines)
        HStack(alignment: .top, spacing: Sizes.gap) {
            Circle()
                .fill(entry.read ? .clear : Palette.textBright)
                .frame(width: dotSize, height: dotSize)
                .frame(width: Sizes.avatarSmall, height: dotLine)
            if state.rooms.room(entry.roomId)?.directUser != nil {
                HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
                    text
                    Line(time, style: .small).layoutPriority(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                Avatar(entry.senderId, entry.senderAvatar, size: Sizes.avatarTimeline, around: Palette.surface)
                VStack(alignment: .leading, spacing: 0) {
                    head {
                        Line(sender, style: .strong, color: Palette.sender(entry.senderId))
                        Line(time, style: .small).layoutPriority(1)
                        if let note { Line(note, style: .small) }
                    }
                    text.frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .padding(Sizes.gap)
        .contentShape(Rectangle())
        .pressable(action: onOpen)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            [entry.read ? nil : "Unread", sender, time, note, entry.text].compactMap(\.self).joined(separator: ", ")
        )
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { onOpen() }
    }

    private func head(@ViewBuilder _ content: () -> some View) -> some View {
        let layout = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
            : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: Sizes.gap))
        return layout(content)
    }
}
