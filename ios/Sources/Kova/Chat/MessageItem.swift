import KovaCore
import SwiftUI

private let groupGap: CGFloat = 14
private let compactGap: CGFloat = 6
let lineGap: CGFloat = 1

func messageGap(compact: Bool) -> CGFloat { compact ? compactGap : groupGap }

let statusSize: CGFloat = 16
let menuLabel = "Message menu"

struct MessageItem: View {
    let row: TextRow
    let opened: [String: Opened]
    let highlighted: String?
    let clock: Clock
    let showThread: Bool
    let histories: [String: EditHistory]
    @Environment(\.chatActions) private var actions
    @Environment(\.preferences) private var preferences
    @Environment(\.people) private var people

    private var message: Message { row.message }
    private var first: Bool { row.start != .same }

    var body: some View {
        let look = preferences?.now
        let openMenu: () -> Void = { actions?.openMenu(row) }
        HStack(alignment: .top, spacing: Sizes.fieldPadding) {
            if look?.showAvatars != false {
                if first {
                    Avatar(message.senderId, message.senderAvatar, size: Sizes.avatarTimeline)
                        .padding(.top, lineGap * 2)
                        .pressable { actions?.openProfile(message) }
                        .accessibilityLabel("Profile of \(shown(message.senderId, message.senderName))")
                } else {
                    Color.clear.frame(width: Sizes.avatarTimeline, height: 1)
                }
            }
            VStack(alignment: .leading, spacing: 0) {
                if first { sender }
                if let reply = message.reply { ReplyLine(reply: reply) }
                if let forwarded = message.forwarded {
                    let given = forwarded.senderName ?? localPart(forwarded.senderId)
                    Remark(text: "Forwarded from \(shown(forwarded.senderId, given))")
                }
                if row.album.isEmpty {
                    single
                } else {
                    AlbumView(
                        head: row, opened: opened, histories: histories,
                        highlighted: highlighted, clock: clock, showThread: showThread
                    )
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .environment(\.messageMenu, openMenu)
            StatusMark(row: row.album.last ?? row)
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .background {
            let highlighted = highlighted == row.key
            (highlighted ? Palette.selected : row.parts.contains { $0.message.mentionsMe } ? Palette.field : .clear)
                .animation(highlighted ? nil : Motion.fade(Motion.Time.markFade), value: highlighted)
                .id(row.key)
        }
        .contentShape(Rectangle())
        .onLongPressGesture { openMenu() }
        .padding(.top, !first ? lineGap : messageGap(compact: look?.compact == true))
        .accessibilityAction(named: menuLabel) { openMenu() }
        .accessibilityActions {
            if let actions, actions.canReply(row) {
                Button(MessageAction.reply.label(for: message)) { actions.reply(row) }
            }
        }
    }

    @ViewBuilder private var single: some View {
        let history = histories[message.id.value]
        if let history { EditHistoryView(id: message.id.value, history: history) }
        MessageContent(row: row, opened: opened[row.key] ?? Opened())
        Footer(message: message, open: history != nil)
        if !message.reactions.isEmpty { Reactions(message: message) }
        if showThread, let thread = message.thread {
            ThreadLine(thread: thread, message: message, clock: clock)
        }
    }

    private var sender: some View {
        HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
            Line(shown(message.senderId, message.senderName), style: .strong, color: Palette.sender(message.senderId))
            Line(row.time, style: .small)
        }
    }

    private func shown(_ userId: String, _ given: String) -> String {
        people?.name(userId, given) ?? given
    }
}

private struct ReplyLine: View {
    let reply: Reply
    @Environment(\.chatActions) private var actions
    @Environment(\.people) private var people

    var body: some View {
        let given = reply.senderName ?? "Someone"
        let name = reply.senderId.map { people?.name($0, given) ?? given } ?? given
        let text = reply.text?.split(separator: "\n", omittingEmptySubsequences: false).first.map(String.init)
            ?? "Loading the original message"
        HStack(spacing: Sizes.gap / 2) {
            Glyph(Icons.reply, size: statusSize, color: Palette.muted)
            Line("\(name): \(text)", style: .label, color: Palette.muted)
        }
        .padding(.vertical, Sizes.gap / 2)
        .messageTap("Show the original") { actions?.jumpTo(reply.eventId) }
    }
}

private struct Remark: View {
    let text: String

    var body: some View {
        HStack(spacing: Sizes.gap / 2) {
            Glyph(Icons.forward, size: statusSize, color: Palette.muted)
            Line(text, style: .label, color: Palette.muted)
        }
    }
}

private struct StatusMark: View {
    let row: TextRow
    @Environment(\.chatActions) private var actions

    var body: some View {
        let message = row.message
        Group {
            if let warning = message.warning {
                Glyph(Icons.shieldAlert, size: statusSize, color: Palette.muted, label: warningText(warning))
            } else if !message.own {
                EmptyView()
            } else if message.state == .sending {
                Glyph(Icons.clock, size: statusSize, color: Palette.dim, label: "Sending")
            } else if message.state == .failed {
                Glyph(Icons.alertCircle, size: statusSize, color: Palette.error, label: "Couldn't send")
            } else if row.lastOwn && row.readByOthers {
                Glyph(Icons.checkAll, size: statusSize, color: Palette.textSecondary, label: "Read")
                    .pressable { actions?.showReaders(row) }
                    .accessibilityHint("Who read it")
            } else if row.lastOwn {
                Glyph(Icons.check, size: statusSize, color: Palette.muted, label: "Sent")
            }
        }
        .padding(.top, Sizes.gap / 2)
    }
}
