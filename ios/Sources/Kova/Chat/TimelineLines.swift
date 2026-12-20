import KovaCore
import SwiftUI

struct DayLine: View {
    let label: String

    var body: some View {
        KovaText(label, style: .label, color: Palette.muted)
            .padding(.horizontal, Sizes.fieldPadding)
            .padding(.top, Sizes.padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityAddTraits(.isHeader)
    }
}

struct NewLine: View {
    var body: some View {
        HStack(spacing: Sizes.gap) {
            Line("New messages", style: .heading, color: Palette.textBright)
            Palette.popoverLine.frame(height: Sizes.line)
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .padding(.top, Sizes.padding)
    }
}

struct ChangeLine: View {
    let row: ChangeRow
    let expanded: Bool
    @Environment(\.chatActions) private var actions

    var body: some View {
        if let run = row.run {
            VStack(alignment: .leading, spacing: 0) {
                if expanded { NoticeLine(icon: row.icon, text: row.text, time: row.time) }
                if row.key == run.head {
                    NoticeLine(
                        icon: Icons.members,
                        text: run.summary,
                        time: row.time,
                        trailing: expanded ? Icons.chevronUp : Icons.chevronDown
                    )
                    .frame(minHeight: Sizes.row)
                    .pressable { actions?.toggleRun(run.head) }
                    .accessibilityHint(expanded ? "Show less" : "Show all \(run.size)")
                }
            }
        } else {
            NoticeLine(icon: row.icon, text: row.text, time: row.time)
        }
    }
}

private struct NoticeLine: View {
    let icon: Icon
    let text: String
    let time: String
    var trailing: Icon?

    var body: some View {
        HStack(spacing: Sizes.fieldPadding) {
            Glyph(icon, size: Sizes.avatarSmall, color: Palette.muted).frame(width: Sizes.avatarTimeline)
            KovaText(text, style: .label, color: Palette.muted, lines: 2)
            Line(time, style: .small, color: Palette.dim)
            if let trailing { Glyph(trailing, size: Sizes.avatarSmall, color: Palette.dim) }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .padding(.vertical, Sizes.gap / 2)
        .accessibilityElement(children: .combine)
    }
}

@MainActor
func hiddenReason(_ row: ChatRow, _ blocks: Blocks?) -> String? {
    guard let message = row.text?.message, !message.own, let blocks,
          !blocks.shown.contains(message.id.value)
    else { return nil }
    return blocks.person(message.senderId)
}

@MainActor
func hiddenRun(_ newestFirst: [ChatRow], _ index: Int, _ blocks: Blocks?) -> [String] {
    var run: [String] = []
    var position = index
    while position >= 0, hiddenReason(newestFirst[position], blocks) != nil,
          let id = newestFirst[position].text?.message.id.value {
        run.append(id)
        position -= 1
    }
    return run
}

struct HiddenLine: View {
    let reason: String
    let onShow: () -> Void

    var body: some View {
        HStack(spacing: Sizes.fieldPadding) {
            Glyph(Icons.ban, size: Sizes.avatarSmall, color: Palette.muted)
            KovaText(reason, style: .label, color: Palette.muted).frame(maxWidth: .infinity, alignment: .leading)
            TextLink("Show", onClick: onShow)
        }
        .padding(.horizontal, Sizes.fieldPadding)
    }
}

struct UnreadBar: View {
    let time: String
    let onJump: () -> Void

    var body: some View {
        HStack(spacing: Sizes.gap) {
            Line("New messages", style: .heading, color: Palette.textBright)
            Line("since \(time)", style: .label).frame(maxWidth: .infinity, alignment: .leading)
            Line("Jump", style: .label, color: Palette.textBright)
            Glyph(Icons.arrowUp, size: Sizes.avatarSmall, color: Palette.textBright)
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .frame(maxWidth: .infinity, minHeight: Sizes.row)
        .background(Palette.selected)
        .pressable(action: onJump)
        .accessibilityElement(children: .combine)
        .accessibilityHint("Jump to first unread")
    }
}

struct RoomStart: View {
    let state: AppState
    let room: RoomSummary
    @Environment(\.people) private var people
    private let textWidth: CGFloat = 420

    var body: some View {
        let name = room.directUser.map { people?.name($0, room.name) ?? room.name } ?? room.name
        let alone = room.joinedMembers <= 1
        ScrollView {
            VStack(alignment: .leading, spacing: Sizes.fieldPadding) {
                Avatar(room.directUser ?? room.id, room.avatar, size: Sizes.avatarCard)
                KovaText(
                    room.isDirect ? "This is the start of your conversation with \(name)" : "Welcome to \(name)",
                    style: .title
                )
                if !room.topic.isEmpty { KovaText(room.topic, color: Palette.textSecondary) }
                KovaText(
                    room.replacedBy != nil
                        ? "Nothing was written here before the room was replaced."
                        : alone && !room.may(\.invite)
                        ? "You are the only one here."
                        : !room.may(\.sendMessages)
                        ? "This is the beginning of the room. Nothing was written here yet."
                        : alone
                        ? "You are the only one here, so nobody else sees new messages. Invite someone or leave the room."
                        : "This is the beginning of the room. Send the first message below.",
                    color: Palette.muted
                )
                if alone, !room.isDirect, room.may(\.invite) {
                    KovaButton("Invite people", icon: Icons.accountPlus) { state.page = .invite(id: room.id) }
                }
            }
            .frame(maxWidth: textWidth, alignment: .leading)
            .padding(Sizes.padding)
            .frame(maxWidth: .infinity, minHeight: 0)
        }
        .defaultScrollAnchor(.center)
    }
}

struct ReplacedBanner: View {
    let state: AppState
    let room: RoomSummary

    var body: some View {
        HStack(spacing: Sizes.fieldPadding) {
            KovaText("This room has been replaced. The conversation goes on in the new one.", style: .label)
                .frame(maxWidth: .infinity, alignment: .leading)
            KovaButton("Go to the new room", kind: .primary) {
                state.client.changeMembership(change: .followUpgrade(value: room.id))
            }
        }
        .padding(Sizes.fieldPadding)
        .background(Palette.field.ignoresSafeArea(edges: .bottom))
    }
}
