import KovaCore
import SwiftUI

private let barHeight: CGFloat = 4
private let blockWidth: CGFloat = 420
private let stayOpen = "Keep Kova open until it is done."

extension View {
    func sendsDirectly(
        _ shown: Binding<Bool>,
        _ state: AppState,
        to userId: String,
        onPicked: @escaping () -> Void = {}
    ) -> some View {
        fileImporter(isPresented: shown, allowedContentTypes: [.item]) { result in
            guard case .success(let file) = result else { return }
            state.sendDirectly(file, to: userId)
            onPicked()
        }
    }
}

struct TransferRow: View {
    let state: AppState
    let transfer: Transfer
    var joined = false

    var body: some View {
        let look = state.preferences.now
        let sender = transfer.sender(state.people.userId)
        let own = sender == state.people.userId
        let name = (own ? state.rooms.view.own?.name : person) ?? localPart(sender)
        let avatar = own ? state.rooms.view.own?.avatar : state.rooms.direct(with: transfer.userId)?.avatar
        HStack(alignment: .top, spacing: Sizes.fieldPadding) {
            if look.showAvatars {
                if joined {
                    Color.clear.frame(width: Sizes.avatarTimeline, height: 1)
                } else {
                    Avatar(sender, avatar, size: Sizes.avatarTimeline)
                }
            }
            VStack(alignment: .leading, spacing: Sizes.gap / 2) {
                if !joined {
                    HStack(alignment: .firstTextBaseline, spacing: Sizes.gap) {
                        Line(name, style: .strong, color: Palette.sender(sender))
                        Line(state.clock.recent(transfer.atMs), style: .small)
                    }
                }
                block
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .padding(.top, joined ? lineGap : messageGap(compact: look.compact))
        .contentShape(Rectangle())
        .onLongPressGesture { openMenu() }
        .accessibilityElement(children: .contain)
        .accessibilityActions { if transfer.stage.ended { Button("Transfer menu", action: openMenu) } }
        .onChange(of: transfer.stage) { _, _ in
            UIAccessibility.post(notification: .announcement, argument: "\(transfer.name), \(status)")
        }
        .id(transfer.id)
    }

    private var person: String? { state.transferPerson(transfer.userId) }

    private var status: String {
        transfer.status(person, done: state.transfers.done[transfer.id] ?? 0, missing: missing)
    }

    private var missing: Bool { state.transfers.missing.contains(transfer.id) }

    private var block: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: Sizes.fieldPadding) {
                Glyph(Icons.file)
                KovaText(transfer.name, lines: 2).frame(maxWidth: .infinity, alignment: .leading)
            }
            if case .running = transfer.stage { bar.padding(.top, Sizes.gap) }
            KovaText(status, style: .label, color: failed ? Palette.error : Palette.textSecondary)
                .padding(.top, Sizes.gap / 2)
            if transfer.stage.running { KovaText(stayOpen, style: .small) }
            FlowLayout(spacing: Sizes.padding) { buttons }
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .padding(.vertical, Sizes.gap)
        .frame(maxWidth: blockWidth, alignment: .leading)
        .background(Palette.field, in: Shapes.small)
    }

    private var failed: Bool {
        if case .failed = transfer.stage { true } else { false }
    }

    @ViewBuilder private var buttons: some View {
        let transfers = state.transfers
        switch transfer.stage {
        case .offered where transfer.incoming:
            TextLink("Save") { transfers.accept(transfer) }
            TextLink("Decline") { transfers.end(transfer.id) }
        case .offered, .connecting, .running:
            TextLink("Cancel") { transfers.end(transfer.id) }
        case .finished where transfer.incoming && !missing:
            TextLink("Open") { transfers.open(transfer) }
        default: EmptyView()
        }
    }

    private var bar: some View {
        let share = min(Double(state.transfers.done[transfer.id] ?? 0) / Double(max(transfer.size, 1)), 1)
        return Shapes.small
            .fill(Palette.selected)
            .frame(height: barHeight)
            .overlay { Shapes.small.fill(Palette.accent).scaleEffect(x: share, anchor: .leading) }
            .accessibilityElement()
            .accessibilityLabel("Progress")
            .accessibilityValue("\(Int(share * 100)) percent")
    }

    private func openMenu() {
        guard transfer.stage.ended else { return }
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        state.show(.transferMenu(transfer))
    }
}

struct TransferMenu: View {
    let state: AppState
    let transfer: Transfer
    let onClosed: () -> Void

    var body: some View {
        let saved = if case .finished = transfer.stage { transfer.incoming } else { false }
        Sheet(title: transfer.name, onClosed: onClosed) { sheet in
            MenuRow(
                Icons.delete,
                "Remove from this device",
                detail: saved ? "The file you saved stays." : nil
            ) { sheet.close { state.transfers.forget(transfer.id) } }
        }
    }
}
