import SwiftUI

struct Choices: Codable, Equatable {
    var notifications = true
    var readReceipts = true
    var typingNotices = true
    var alwaysRemovesLocation = false
    var hidesAddress = false
    var hidesAddressInCalls = false
    var sharesReports: Bool?
    var reportsSince: Date?
    var clock24h = usesClock24h
    var compact = false
    var showAvatars = true
    var roundAvatars = false
    var showRoomChanges = true
    var animateGifs = true
    var animations = true
    var muteSounds = true
    var showUnjoinedRooms = true
    var hideMutedRooms = false
    var linkPreviews = true
    var encryptedLinkPreviews = false
    var noiseSuppression = true
    var inputVolume = 100
    var outputVolume = 100

    private static var usesClock24h: Bool {
        let format = DateFormatter.dateFormat(fromTemplate: "j", options: 0, locale: .current)
        return format?.contains("a") != true
    }
}

extension Choices {
    init(from decoder: Decoder) throws {
        self.init()
        let saved = try decoder.container(keyedBy: CodingKeys.self)
        func read<T: Decodable>(_ key: CodingKeys, _ place: WritableKeyPath<Choices, T>) {
            if let value = try? saved.decode(T.self, forKey: key) { self[keyPath: place] = value }
        }
        read(.notifications, \.notifications)
        read(.readReceipts, \.readReceipts)
        read(.typingNotices, \.typingNotices)
        read(.alwaysRemovesLocation, \.alwaysRemovesLocation)
        read(.hidesAddress, \.hidesAddress)
        read(.hidesAddressInCalls, \.hidesAddressInCalls)
        sharesReports = try? saved.decodeIfPresent(Bool.self, forKey: .sharesReports)
        reportsSince = try? saved.decodeIfPresent(Date.self, forKey: .reportsSince)
        read(.clock24h, \.clock24h)
        read(.compact, \.compact)
        read(.showAvatars, \.showAvatars)
        read(.roundAvatars, \.roundAvatars)
        read(.showRoomChanges, \.showRoomChanges)
        read(.animateGifs, \.animateGifs)
        read(.animations, \.animations)
        read(.muteSounds, \.muteSounds)
        read(.showUnjoinedRooms, \.showUnjoinedRooms)
        read(.hideMutedRooms, \.hideMutedRooms)
        read(.linkPreviews, \.linkPreviews)
        read(.encryptedLinkPreviews, \.encryptedLinkPreviews)
        read(.noiseSuppression, \.noiseSuppression)
        read(.inputVolume, \.inputVolume)
        read(.outputVolume, \.outputVolume)
    }
}

@MainActor @Observable
final class Preferences {
    private static let choicesKey = "choices"
    private static let askedKey = "asked_to_notify"
    @ObservationIgnored private let store: UserDefaults
    private(set) var now: Choices
    private(set) var askedToNotify: Bool

    init(store: UserDefaults = .standard) {
        self.store = store
        now = store.data(forKey: Self.choicesKey)
            .flatMap { try? JSONDecoder().decode(Choices.self, from: $0) } ?? Choices()
        askedToNotify = store.bool(forKey: Self.askedKey)
        Motion.wanted = now.animations
    }

    func change(_ update: (inout Choices) -> Void) {
        update(&now)
        Motion.wanted = now.animations
        if let saved = try? JSONEncoder().encode(now) { store.set(saved, forKey: Self.choicesKey) }
    }

    func notifyAsked() {
        askedToNotify = true
        store.set(true, forKey: Self.askedKey)
    }

}
