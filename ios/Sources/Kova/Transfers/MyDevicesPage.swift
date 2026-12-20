import KovaCore
import SwiftUI

let myDevices = "My devices"

struct MyDevicesPage: View {
    let state: AppState
    let onBack: () -> Void
    @State private var picking = false

    var body: some View {
        let own = state.people.userId
        let transfers = state.transfers.with(own)
        VStack(spacing: 0) {
            Header(myDevices, back: onBack)
            if transfers.isEmpty {
                NoTransfers { picking = true }
                    .sendsDirectly($picking, state, to: own)
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(transfers, id: \.id) { TransferRow(state: state, transfer: $0) }
                    }
                    .padding(.vertical, Sizes.gap)
                }
                .defaultScrollAnchor(.bottom)
                .frame(maxHeight: .infinity)
                KovaButton("Send a file", icon: Icons.file, wide: true) { picking = true }
                    .sendsDirectly($picking, state, to: own)
                    .padding(.horizontal, Sizes.gap)
                    .padding(.bottom, Sizes.gap)
            }
        }
        .background(Palette.background.ignoresSafeArea())
        .onAppear { state.transfersSeen(own) }
    }
}

private struct NoTransfers: View {
    let onSend: () -> Void
    private let textWidth: CGFloat = 420

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Sizes.fieldPadding) {
                Glyph(Icons.send, size: Sizes.avatarCard / 2, color: Palette.textSecondary)
                    .frame(width: Sizes.avatarCard, height: Sizes.avatarCard)
                    .background(Palette.field, in: Shapes.avatar(Sizes.avatarCard))
                KovaText("Send files to your other devices", style: .title)
                KovaText("Files you send here go straight to your other device.", color: Palette.muted)
                KovaButton("Send a file", icon: Icons.file, onClick: onSend)
            }
            .frame(maxWidth: textWidth, alignment: .leading)
            .padding(Sizes.padding)
            .frame(maxWidth: .infinity, minHeight: 0)
        }
        .defaultScrollAnchor(.center)
        .frame(maxHeight: .infinity)
    }
}
