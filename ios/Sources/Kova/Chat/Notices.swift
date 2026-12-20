import Foundation
import KovaCore

func named(_ notice: Notice, _ nicknames: [String: String]) -> Notice {
    guard !nicknames.isEmpty else { return notice }
    var shown = notice
    shown.senderName = nicknames[notice.senderId] ?? notice.senderName
    shown.subjectName = nicknames[notice.subjectId] ?? notice.subjectName
    if case .roles(let changes) = notice.change {
        shown.change = .roles(
            value: changes.map { RoleChange(userId: nicknames[$0.userId] ?? $0.userId, level: $0.level) }
        )
    }
    return shown
}

func noticeIcon(_ change: StateChange) -> Icon {
    switch change {
    case .joined: Icons.logIn
    case .left: Icons.logOut
    case .invited, .askedToJoin: Icons.accountPlus
    case .kicked, .stoppedAsking, .requestDeclined: Icons.accountRemove
    case .banned, .unbanned: Icons.ban
    case .renamed, .avatarChanged: Icons.accountEdit
    case .roomName, .topic: Icons.edit
    case .roomAvatar: Icons.image
    case .encrypted: Icons.lock
    case .pinned, .pinsChanged: Icons.pin
    case .unpinned: Icons.pinOff
    default: Icons.settings
    }
}

func summary(_ members: [(name: String, verb: Verb)]) -> String {
    var seen = Set<String>()
    var verbs: [Verb] = []
    var names: [Verb: [String]] = [:]
    for (name, verb) in members where seen.insert("\(name)\u{0}\(verb.one)\u{0}\(verb.many)").inserted {
        if names[verb] == nil { verbs.append(verb) }
        names[verb, default: []].append(name)
    }
    return verbs.map { verb in
        let found = names[verb] ?? []
        switch found.count {
        case 1: return "\(found[0]) \(verb.one)"
        case 2: return "\(found[0]) and 1 other \(verb.many)"
        default: return "\(found[0]) and \(found.count - 1) others \(verb.many)"
        }
    }
    .joined(separator: ", ")
}

private let mapZoom = 16
private let kilobyte = 1024.0
private let wholeFrom = 10.0
private let units = ["B", "KB", "MB", "GB"]

func undecryptableText(_ reason: UndecryptableReason) -> String {
    switch reason {
    case .waitingForKey: "Waiting for the key to this message."
    case .sentBeforeYouJoined: "This message was sent before you joined, so you can't read it."
    case .backupIsOff: "The key to this message is not on this device, and key backup is off."
    case .identityChanged: "You can't read this message because the sender's identity changed."
    case .unverifiedDevice:
        "You can't read this message because the sender's device is not verified."
    case .unknownDevice: "You can't read this message because it comes from an unknown device."
    case .ownDeviceUnverified:
        "The sender only writes to verified devices. Verify this one in Settings, Encryption."
    }
}

func warningText(_ warning: MessageWarning) -> String {
    switch warning {
    case .notEncrypted: "This message is not encrypted"
    case .unverifiedPerson: "Sent by a person you have not verified"
    case .identityChanged: "The sender's identity changed since you verified them"
    case .unverifiedDevice: "Sent from a device its owner has not verified"
    case .unknownDevice: "Sent from an unknown or deleted device"
    case .uncertainOrigin: "It is not certain who sent this message"
    case .wrongSender: "The sender does not match the device it came from"
    }
}

func mapLink(_ place: MapPlace) -> String {
    "https://www.openstreetmap.org/?mlat=\(place.latitude)&mlon=\(place.longitude)"
        + "#map=\(mapZoom)/\(place.latitude)/\(place.longitude)"
}

func sizeLabel(_ bytes: UInt64?) -> String {
    guard let bytes else { return "" }
    var value = Double(bytes)
    var unit = 0
    while value >= kilobyte, unit < units.count - 1 {
        value /= kilobyte
        unit += 1
    }
    let digits = unit == 0 || value >= wholeFrom ? 0 : 1
    return String(format: "%.\(digits)f %@", locale: Locale(identifier: "en_US_POSIX"), value, units[unit])
}

func durationLabel(_ milliseconds: UInt64?) -> String {
    let seconds = (milliseconds ?? 0) / 1000
    let hours = seconds / 3600
    let minutes = seconds / 60 % 60
    let rest = String(format: "%02d", seconds % 60)
    return hours > 0 ? "\(hours):\(String(format: "%02d", minutes)):\(rest)" : "\(minutes):\(rest)"
}

func localPart(_ userId: String) -> String {
    let name = userId.hasPrefix("@") ? userId.dropFirst() : userId[...]
    return String(name.prefix { $0 != ":" })
}

func typingText(_ names: [String]) -> String? {
    switch names.count {
    case 0: nil
    case 1: "\(names[0]) is typing"
    case 2: "\(names[0]) and \(names[1]) are typing"
    default: "Several people are typing"
    }
}

func plainOf(_ message: Message) -> String {
    switch message.body {
    case .text(let plain, _): plain
    default: richText(message.body).map(plainText) ?? ""
    }
}

private let smallMark = "-# "

func previewText(_ message: Message) -> String {
    let caption = plainOf(message)
    switch message.body {
    case .text(let plain, _):
        return plain.split(separator: "\n")
            .map { ($0.hasPrefix(smallMark) ? $0.dropFirst(smallMark.count) : $0).trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty && !$0.hasPrefix("```") }
            .joined(separator: " ")
    case .image(let value): return caption.isEmpty ? (value.sticker ? "Sticker" : "Image") : caption
    case .video: return caption.isEmpty ? "Video" : caption
    case .audio(let value):
        return caption.isEmpty ? (value.voice ? "Voice message" : value.name) : caption
    case .file(let value): return caption.isEmpty ? value.name : caption
    case .gallery: return caption.isEmpty ? "Sent an album" : caption
    case .poll(let value): return value.question
    case .location(_, let text): return text
    case .undecryptable(let reason): return undecryptableText(reason)
    case .redacted: return "Message deleted."
    case .unsupported: return "Kova can't show this message."
    }
}
