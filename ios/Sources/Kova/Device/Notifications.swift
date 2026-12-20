import KovaCore
import UserNotifications

private let messages = "messages"
private let readOnlyMessages = "read-only-messages"
let invitesPlace = "invites"
private let answerAction = "answer"
private let readAction = "read"
private let incomingCall = "incoming-call"
private let offerPrefix = "offer "
private let roomKey = "room"
private let threadKey = "thread"

struct NotificationPlace: Equatable {
    let roomId: String
    let threadId: String?

    var tag: String { [roomId, threadId].compactMap(\.self).joined(separator: " ") }
}

enum MessageNotifications {
    static func register() {
        let reply = UNTextInputNotificationAction(
            identifier: answerAction, title: "Reply", options: [],
            textInputButtonTitle: "Send", textInputPlaceholder: "Reply"
        )
        let read = UNNotificationAction(identifier: readAction, title: "Mark as read", options: [])
        let category = UNNotificationCategory(identifier: messages, actions: [reply, read], intentIdentifiers: [])
        let readOnly = UNNotificationCategory(identifier: readOnlyMessages, actions: [read], intentIdentifiers: [])
        UNUserNotificationCenter.current().setNotificationCategories([category, readOnly])
    }

    static func post(
        direct: Bool, roomId: String, threadId: String?, senderName: String, roomName: String, body: String,
        quiet: Bool, invite: Bool, writable: Bool
    ) {
        let content = UNMutableNotificationContent()
        content.title = direct ? senderName : roomName
        if !direct { content.subtitle = senderName }
        content.body = body
        let sound = UNNotificationSoundName(invite ? "Invite.wav" : "Message.wav")
        content.sound = quiet ? nil : UNNotificationSound(named: sound)
        content.interruptionLevel = quiet ? .passive : .active
        content.threadIdentifier = NotificationPlace(roomId: roomId, threadId: threadId).tag
        if !invite { content.categoryIdentifier = writable ? messages : readOnlyMessages }
        content.userInfo = [roomKey: invite ? invitesPlace : roomId, threadKey: threadId ?? ""]
        let request = UNNotificationRequest(identifier: UUID().uuidString, content: content, trigger: nil)
        UNUserNotificationCenter.current().add(request)
    }

    static func offer(_ id: String, title: String, body: String, roomId: String?) {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        content.sound = .default
        if let roomId { content.userInfo = [roomKey: roomId] }
        UNUserNotificationCenter.current()
            .add(UNNotificationRequest(identifier: offerPrefix + id, content: content, trigger: nil))
    }

    static func clearOffer(_ id: String) {
        let center = UNUserNotificationCenter.current()
        center.removePendingNotificationRequests(withIdentifiers: [offerPrefix + id])
        center.removeDeliveredNotifications(withIdentifiers: [offerPrefix + id])
    }

    static func ringing(_ call: IncomingCall?) {
        let center = UNUserNotificationCenter.current()
        guard let call, !call.silent else {
            center.removeDeliveredNotifications(withIdentifiers: [incomingCall])
            center.removePendingNotificationRequests(withIdentifiers: [incomingCall])
            return
        }
        let content = UNMutableNotificationContent()
        content.title = call.name
        content.body = callLabel(call)
        content.sound = .ringtoneSoundNamed(UNNotificationSoundName("Ringtone.wav"))
        content.interruptionLevel = .timeSensitive
        content.userInfo = [roomKey: call.roomId]
        center.add(UNNotificationRequest(identifier: incomingCall, content: content, trigger: nil))
    }

    static func presentation(_ notification: UNNotification) -> UNNotificationPresentationOptions {
        notification.request.content.interruptionLevel == .passive ? [.list] : [.banner, .list, .sound]
    }

    static func clear(_ roomId: String) {
        let center = UNUserNotificationCenter.current()
        center.getDeliveredNotifications { found in
            let matching = found.filter { ($0.request.content.userInfo[roomKey] as? String) == roomId }
            center.removeDeliveredNotifications(withIdentifiers: matching.map(\.request.identifier))
        }
    }

    static func clearAll() { UNUserNotificationCenter.current().removeAllDeliveredNotifications() }

    static func place(_ response: UNNotificationResponse) -> NotificationPlace? {
        let info = response.notification.request.content.userInfo
        guard let roomId = info[roomKey] as? String else { return nil }
        let thread = info[threadKey] as? String
        return NotificationPlace(roomId: roomId, threadId: thread?.isEmpty == false ? thread : nil)
    }

    static func answered(_ response: UNNotificationResponse) -> String? {
        guard response.actionIdentifier == answerAction else { return nil }
        let body = (response as? UNTextInputNotificationResponse)?.userText
            .trimmingCharacters(in: .whitespacesAndNewlines)
        return body?.isEmpty == false ? body : nil
    }

    static func markedRead(_ response: UNNotificationResponse) -> Bool { response.actionIdentifier == readAction }
}
