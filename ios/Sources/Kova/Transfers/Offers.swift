import KovaCore
import SwiftUI

extension AppState {
    func transferPerson(_ userId: String) -> String? {
        guard userId != people.userId else { return nil }
        return people.name(userId, rooms.direct(with: userId)?.name ?? localPart(userId))
    }

    func transferChanged(_ transfer: Transfer) {
        transfers.changed(transfer, seen: showsTransfers(transfer.userId))
        rooms.offersChanged(transfers.waiting)
    }

    func transfersSeen(_ userId: String) {
        transfers.seen(userId)
        rooms.offersChanged(transfers.waiting)
    }

    func showsTransfers(_ userId: String) -> Bool {
        userId == people.userId ? page == .myDevices : chat?.room.partner == userId
    }

    func announce(_ transfer: Transfer, visible: Bool) {
        guard transfer.incoming else { return }
        guard transfer.stage == .offered else {
            MessageNotifications.clearOffer(transfer.id)
            return
        }
        let userId = transfer.userId
        let room = rooms.direct(with: userId)
        guard !visible || !showsTransfers(userId),
              preferences.now.notifications, blocks.person(userId) == nil,
              room.map({ rooms.isMuted($0.id) }) != true
        else { return }
        let name = transferPerson(userId)
        MessageNotifications.offer(
            transfer.id,
            title: name ?? myDevices,
            body: name.map { "\($0) wants to send you \(transfer.name)" }
                ?? "\(transfer.name) from your other device",
            roomId: name == nil ? userId : room?.id
        )
    }
}
