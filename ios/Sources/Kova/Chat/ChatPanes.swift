import KovaCore
import SwiftUI

struct MessageEntry<Below: View, Trailing: View>: View {
    let senderId: String
    let senderName: String
    let avatar: MediaRef?
    let time: String
    let text: AttributedString
    let place: String?
    let lines: Int
    let onClick: () -> Void
    let below: Below
    let trailing: Trailing
    @Environment(\.people) private var people

    init(
        senderId: String,
        senderName: String,
        avatar: MediaRef?,
        time: String,
        text: AttributedString,
        place: String? = nil,
        lines: Int = 3,
        onClick: @escaping () -> Void,
        @ViewBuilder below: () -> Below = { EmptyView() },
        @ViewBuilder trailing: () -> Trailing = { EmptyView() }
    ) {
        self.senderId = senderId
        self.senderName = senderName
        self.avatar = avatar
        self.time = time
        self.text = text
        self.place = place
        self.lines = lines
        self.onClick = onClick
        self.below = below()
        self.trailing = trailing()
    }

    init(
        senderId: String,
        senderName: String,
        avatar: MediaRef?,
        time: String,
        text: String,
        place: String? = nil,
        lines: Int = 3,
        onClick: @escaping () -> Void,
        @ViewBuilder below: () -> Below = { EmptyView() },
        @ViewBuilder trailing: () -> Trailing = { EmptyView() }
    ) {
        self.init(
            senderId: senderId, senderName: senderName, avatar: avatar, time: time,
            text: AttributedString(text.withColorCross), place: place, lines: lines,
            onClick: onClick, below: below, trailing: trailing
        )
    }

    var body: some View {
        HStack(alignment: .top, spacing: Sizes.fieldPadding) {
            Avatar(senderId, avatar, size: Sizes.avatarTimeline)
            VStack(alignment: .leading, spacing: Sizes.gap / 4) {
                HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
                    Line(people?.name(senderId, senderName) ?? senderName, style: .strong, color: Palette.sender(senderId))
                    Line(time, style: .small)
                }
                if let place { Line(place, style: .label, color: Palette.muted) }
                Text(text).type(.body).lineLimit(lines)
                below
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            trailing
        }
        .padding(.horizontal, Sizes.gap)
        .padding(.vertical, Sizes.fieldPadding)
        .pressable(action: onClick)
    }
}

struct PinsPane: View {
    let state: AppState
    let chat: ChatModel

    var body: some View {
        ListPane("Pinned messages", onBack: { chat.closeSide() }) {
            if chat.pinned.isEmpty {
                Note(chat.pins.isEmpty ? "This room has no pinned messages yet." : "Loading pinned messages")
            }
            ForEach(chat.pinned, id: \.key) { row in
                let message = row.message
                MessageEntry(
                    senderId: message.senderId,
                    senderName: message.senderName,
                    avatar: message.senderAvatar,
                    time: state.clock.moment(message.timestampMs),
                    text: previewText(message),
                    onClick: { state.jumpTo(chat.room.id, message.id.value) },
                    below: { EmptyView() },
                    trailing: {
                        if chat.mayPin {
                            IconButton(Icons.pinOff, "Unpin") { state.client.pin(id: message.id, pinned: false) }
                        }
                    }
                )
            }
        }
    }
}

struct ThreadsPane: View {
    let state: AppState
    let chat: ChatModel

    var body: some View {
        ListPane("Threads", onBack: { chat.closeSide() }) {
            let threads = chat.threads
            if threads?.isEmpty != false {
                Note(threads == nil ? "Loading threads" : "This room has no threads yet.")
            }
            ForEach(threads ?? [], id: \.rootId) { thread in
                let root = thread.root
                MessageEntry(
                    senderId: root.senderId,
                    senderName: root.senderName,
                    avatar: root.senderAvatar,
                    time: state.clock.moment(root.timestampMs),
                    text: root.text,
                    lines: 2,
                    onClick: { chat.openThread(thread.rootId) },
                    below: { latest(thread) },
                    trailing: { EmptyView() }
                )
            }
            if chat.moreThreads {
                TextLink("Older threads") { state.client.thread(command: .loadMoreThreads) }
            }
        }
    }

    private func latest(_ thread: ThreadEntry) -> some View {
        let style = thread.unread ? TypeStyle.label.with(face: .semibold) : .label
        return HStack(spacing: Sizes.gap) {
            Line(repliesLabel(thread.replies), style: style, color: thread.unread ? Palette.textBright : Palette.textSecondary)
            if let latest = thread.latest {
                Avatar(latest.senderId, latest.senderAvatar, size: Sizes.avatarSmall)
                Line(latest.text, style: .label).frame(maxWidth: .infinity, alignment: .leading)
                Line(state.clock.moment(latest.timestampMs), style: .small)
            }
        }
    }
}
