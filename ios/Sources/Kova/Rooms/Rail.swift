import KovaCore
import SwiftUI

private let itemHeight: CGFloat = 56
private let markSize: CGFloat = 8
private let markInset: CGFloat = 4
private let countSize: CGFloat = 12
private let joiningOpacity = 0.45

struct Rail: View {
    let view: RoomsView
    let actions: RoomsActions

    var body: some View {
        ScrollView {
            LazyVStack(spacing: Sizes.gap / 4) {
                ForEach(view.navigation.rail, id: \.place) { item in
                    RailTile(item: item, open: item.place == view.place, actions: actions)
                }
                ForEach(view.arriving, id: \.address) { ArrivingTile(space: $0) }
                if !view.navigation.rail.isEmpty {
                    IconTile(icon: Icons.add, label: "Create or join a space", onClick: actions.addSpace)
                }
            }
            .padding(.vertical, Sizes.gap / 2)
        }
        .scrollIndicators(.hidden)
        .frame(width: Sizes.rail)
        .frame(maxHeight: .infinity)
        .background(Palette.background.ignoresSafeArea())
    }
}

private struct RailTile: View {
    let item: RailItem
    let open: Bool
    let actions: RoomsActions

    var body: some View {
        ZStack {
            switch item.place {
            case .direct: GlyphTile(icon: Icons.message, open: open, bright: open || item.unread)
            case .rooms: GlyphTile(icon: Icons.channel, open: open, bright: open || item.unread)
            case .space: SpaceTile(name: item.name, media: item.avatar, open: open)
            }
        }
        .frame(width: Sizes.avatarRail, height: Sizes.avatarRail)
        .frame(maxWidth: .infinity)
        .frame(height: itemHeight)
        .overlay(alignment: .bottomTrailing) { mark }
        .pressable(onLongPress: longPress) { actions.select(item.place) }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(item.name + state)
        .accessibilityAddTraits(open ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { actions.select(item.place) }
    }

    private var state: String {
        if item.mentions > 0 { return ", \(item.mentions) mentions" }
        return item.unread ? ", unread" : ""
    }

    private var longPress: (() -> Void)? {
        guard item.place.space != nil else { return nil }
        return {
            actions.select(item.place)
            actions.spaceMenu()
        }
    }

    @ViewBuilder private var mark: some View {
        if item.mentions > 0 {
            Text(verbatim: String(item.mentions))
                .font(.custom(TypeStyle.Face.semibold.rawValue, fixedSize: countSize))
                .monospacedDigit()
                .foregroundStyle(Palette.textBright)
                .padding(.horizontal, markInset)
                .background(Palette.background, in: Shapes.small)
                .offset(x: -markInset)
        } else if item.unread && !open {
            Circle()
                .fill(Palette.textBright)
                .frame(width: markSize, height: markSize)
                .padding(markInset / 2)
                .background(Palette.background, in: Circle())
                .padding(markInset)
        }
    }
}

private struct ArrivingTile: View {
    let space: Arriving

    var body: some View {
        SpaceTile(name: space.name, media: space.avatar, open: false)
            .frame(width: Sizes.avatarRail, height: Sizes.avatarRail)
            .opacity(joiningOpacity)
            .frame(maxWidth: .infinity)
            .frame(height: itemHeight)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Joining \(space.name)")
    }
}

private struct IconTile: View {
    let icon: Icon
    let label: String
    let onClick: () -> Void

    var body: some View {
        GlyphTile(icon: icon, open: false, bright: false)
            .frame(maxWidth: .infinity)
            .frame(height: itemHeight)
            .pressable(action: onClick)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label)
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { onClick() }
    }
}

private struct GlyphTile: View {
    let icon: Icon
    let open: Bool
    let bright: Bool

    var body: some View {
        Glyph(icon, color: bright ? Palette.textBright : Palette.textSecondary)
            .frame(width: Sizes.avatarRail, height: Sizes.avatarRail)
            .background(open ? Palette.selected : Palette.field)
            .clipShape(open ? AnyShape(Shapes.small) : AnyShape(Circle()))
    }
}
