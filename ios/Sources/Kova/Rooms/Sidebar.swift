import KovaCore
import SwiftUI

private let indentStep: CGFloat = 12
private let deepestIndent = 3
private let markSize: CGFloat = 18
private let noteIcon: CGFloat = 16
private let ring: CGFloat = 2
private let quiet = 0.6

private func indent(_ level: Int) -> CGFloat { indentStep * CGFloat(min(level, deepestIndent)) }

struct SidebarItem: View {
    let row: SidebarRow
    let view: RoomsView
    let actions: RoomsActions
    @Environment(\.people) private var people

    var body: some View {
        switch row {
        case .inbox:
            PageRow(icon: Icons.bellOutline, label: "Inbox", bright: false, note: "") { actions.open(row) }
        case .devices(let unread):
            PageRow(icon: Icons.send, label: myDevices, bright: unread, note: unread ? unreadDot : "") {
                actions.open(row)
            }
        case .invites(let count):
            PageRow(icon: Icons.email, label: "Invites", bright: true, note: String(count)) { actions.open(row) }
        case .header(let title):
            SectionLabel(title)
        case .category(let id, let name, let depth):
            SectionLabel(name)
                .padding(.leading, indent(depth))
                .pressable(onLongPress: { actions.categoryMenu(id, name) }) { actions.categoryMenu(id, name) }
        case .parent(let space, let name):
            HStack(alignment: .bottom, spacing: 0) {
                SectionLabel(name)
                if view.joining.contains(space.id) {
                    Line("Joining", style: .label, color: Palette.dim).padding(.trailing, Sizes.fieldPadding)
                } else {
                    TextLink("Join space") { actions.open(row) }.padding(.trailing, Sizes.fieldPadding)
                }
            }
        case .room(let room):
            RoomItem(
                room: room,
                selected: room.id == view.openRoom,
                joining: view.joining.contains(room.id),
                presence: room.directUser.flatMap { presenceColor(people?.presence[$0]?.presence) },
                onClick: { actions.open(row) },
                onLongClick: { actions.roomMenu(room) }
            )
        case .caller(let caller):
            CallerItem(caller: caller, onClick: { actions.open(row) }, onLongClick: { actions.callerMenu(caller) })
        }
    }
}

private struct PageRow: View {
    let icon: Icon
    let label: String
    let bright: Bool
    let note: String
    let onClick: () -> Void

    var body: some View {
        RowFrame(inset: 0, selected: false, onClick: onClick) {
            Mark { Glyph(icon) }
            Title(text: label, color: bright ? Palette.textBright : Palette.textSecondary, strong: bright)
            NoteText(text: note, color: Palette.textBright)
        }
    }
}

private struct RoomItem: View {
    let room: RoomRow
    let selected: Bool
    let joining: Bool
    let presence: Color?
    let onClick: () -> Void
    let onLongClick: () -> Void
    @Environment(\.people) private var people

    var body: some View {
        let bright = room.unread || room.live
        RowFrame(inset: indent(room.level), selected: selected, onClick: onClick, onLongClick: onLongClick) {
            Mark { symbol }
            Title(text: name, color: color(bright: bright), strong: selected || bright)
            if joining { NoteText(text: "Joining", color: Palette.dim) }
            if room.muted { Glyph(Icons.bellOff, size: noteIcon, color: Palette.dim, label: "Muted") }
            NoteText(text: room.note, color: noteColor)
        }
    }

    private var name: String {
        guard let user = room.directUser else { return room.name }
        return people?.name(user, room.name) ?? room.name
    }

    private func color(bright: Bool) -> Color {
        if selected { return Palette.textBright }
        if bright { return Palette.text }
        return room.joined && !room.muted ? Palette.textSecondary : Palette.dim
    }

    private var noteColor: Color {
        if room.live { return Palette.live }
        return room.joined ? Palette.textBright : Palette.muted
    }

    @ViewBuilder private var symbol: some View {
        let tint = room.live ? Palette.live : Palette.muted
        if room.direct {
            Avatar(room.directUser ?? room.id, room.avatar, size: Sizes.avatarList, presence: presence)
        } else if let picture = room.avatar, !room.voice {
            Avatar(room.id, picture, size: Sizes.avatarList)
        } else if room.voice || room.live {
            Glyph(Icons.volume, size: markSize, color: tint)
        } else {
            Line("#", color: tint)
        }
    }
}

private struct CallerItem: View {
    let caller: Caller
    let onClick: () -> Void
    let onLongClick: () -> Void
    @Environment(\.call) private var call
    @Environment(\.people) private var people

    var body: some View {
        let voice = call?.voice(caller.roomId, caller.userId)
        RowFrame(inset: indent(caller.level) + Sizes.padding * 2, selected: false, onClick: onClick, onLongClick: onLongClick) {
            Avatar(caller.userId, caller.avatar, size: Sizes.avatarSmall)
                .padding(ring)
                .overlay {
                    Shapes.small.strokeBorder(voice?.speaking == true ? Palette.live : .clear, lineWidth: ring)
                }
                .opacity(voice?.muted == true ? quiet : 1)
            Line(people?.name(caller.userId, caller.name) ?? caller.name, style: .label)
                .frame(maxWidth: .infinity, alignment: .leading)
            if call?.silenced(caller.userId) == true { SilencedMark() }
            if let voice { VoiceMarks(voice: voice) }
        }
    }
}

private struct Title: View {
    let text: String
    let color: Color
    let strong: Bool

    var body: some View {
        Line(text, style: strong ? .body.with(face: .semibold) : .body, color: color)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct NoteText: View {
    let text: String
    let color: Color

    var body: some View {
        if !text.isEmpty { Line(text, style: .small, color: color) }
    }
}

private struct Mark<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        content().frame(width: Sizes.avatarList)
    }
}

private struct RowFrame<Content: View>: View {
    let inset: CGFloat
    let selected: Bool
    let onClick: () -> Void
    var onLongClick: (() -> Void)?
    @ViewBuilder let content: () -> Content

    var body: some View {
        HStack(spacing: Sizes.fieldPadding, content: content)
            .padding(.horizontal, Sizes.gap)
            .frame(maxWidth: .infinity, minHeight: Sizes.row, alignment: .leading)
            .background(selected ? Palette.selected : .clear, in: Shapes.small)
            .contentShape(Rectangle())
            .pressable(onLongPress: onLongClick, action: onClick)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
            .padding(.leading, Sizes.gap + inset)
            .padding(.trailing, Sizes.gap)
    }
}
