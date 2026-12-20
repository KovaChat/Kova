import KovaCore
import SwiftUI

private let normalVolume: UInt32 = 100

@MainActor @Observable
final class CallModel {
    @ObservationIgnored private let client: Client
    let volumes: Volumes
    private(set) var state: CallState?
    var elsewhere: CallElsewhere?
    let sounds: SoundsModel
    private(set) var open = false
    var small = false
    private(set) var startedAt: Date?
    var focused: String?
    @ObservationIgnored var onChoice: (MuteSound) -> Void = { _ in }
    @ObservationIgnored private var asked = AskedSound()
    @ObservationIgnored private var muted = false
    @ObservationIgnored private var deafened = false
    @ObservationIgnored private var shownVideo = true
    @ObservationIgnored private var visible = true

    init(_ client: Client) {
        self.client = client
        volumes = Volumes(client)
        sounds = SoundsModel(client)
    }

    func update(_ next: CallState?) {
        let before = state
        let starts = next != nil && next?.roomId != before?.roomId
        if starts || next == nil {
            asked = AskedSound()
            startedAt = nil
            sounds.callChanged(next?.roomId)
            focused = nil
            shownVideo = true
            open = starts
        }
        if let next {
            if startedAt == nil, let connected = next.connectedAt {
                startedAt = Date(timeIntervalSinceNow: -TimeInterval(connected) / 1000)
            }
            if starts { restoreAudio(next) }
            if let sound = asked.answer(muted: next.muted, deafened: next.deafened) { onChoice(sound) }
            if !tiles(next).contains(where: { $0.key == focused }) { focused = nil }
        }
        state = next
        syncVideo()
    }

    func show(_ shown: Bool) {
        open = shown
        syncVideo()
    }

    func appShown(_ shown: Bool) {
        visible = shown
        syncVideo()
    }

    func watch(_ device: String, _ watch: Bool) {
        client.watchStream(device: device, watch: watch)
        focused = watch ? screenKey(device) : nil
    }

    func toggleMute() {
        guard let now = state else { return }
        muted = !now.muted
        asked.muted = muted
        client.setMuted(muted: muted)
    }

    func toggleDeafen() {
        guard let now = state else { return }
        deafened = !now.deafened
        asked.deafened = deafened
        client.setDeafened(deafened: deafened)
    }

    func apply(_ choices: Choices) {
        client.setCallDevices(
            choice: DeviceChoice(
                microphone: nil,
                speaker: nil,
                camera: nil,
                cameraResolution: .p720,
                inputVolume: UInt32(max(choices.inputVolume, 0)),
                outputVolume: UInt32(max(choices.outputVolume, 0)),
                noiseSuppression: choices.noiseSuppression
            )
        )
    }

    func voice(_ roomId: String, _ userId: String) -> Voice? {
        guard let state, state.roomId == roomId else { return nil }
        return voiceOf(state.participants.filter { $0.userId == userId })
    }

    func silenced(_ userId: String) -> Bool { volumes.of(userId).muted }

    private func restoreAudio(_ next: CallState) {
        if deafened && !next.deafened {
            client.setDeafened(deafened: true)
        } else if muted && !next.muted {
            client.setMuted(muted: true)
        }
    }

    private func syncVideo() {
        guard state != nil else { return }
        let shown = open && visible
        if shown != shownVideo {
            shownVideo = shown
            client.showVideo(show: shown)
        }
    }
}

@MainActor @Observable
final class Volumes {
    private static let normal = PersonVolume(muted: false, voice: normalVolume, stream: normalVolume, soundboard: normalVolume)
    private static let storeKey = "call_volumes"
    @ObservationIgnored private let client: Client
    private var people: [String: PersonVolume] = [:]

    init(_ client: Client) {
        self.client = client
        let saved = UserDefaults.standard.dictionary(forKey: Self.storeKey) as? [String: String] ?? [:]
        for (userId, text) in saved { if let volume = readVolume(text) { people[userId] = volume } }
        client.setPersonVolumes(people: people)
    }

    func of(_ userId: String) -> PersonVolume { people[userId] ?? Self.normal }

    func change(_ userId: String, _ volume: PersonVolume) {
        people[userId] = volume == Self.normal ? nil : volume
        client.setPersonVolumes(people: people)
    }

    func save(_ userId: String) {
        var saved = UserDefaults.standard.dictionary(forKey: Self.storeKey) as? [String: String] ?? [:]
        saved[userId] = people[userId].map(writtenVolume)
        UserDefaults.standard.set(saved, forKey: Self.storeKey)
    }
}

func writtenVolume(_ volume: PersonVolume) -> String {
    "\(volume.muted) \(volume.voice) \(volume.stream) \(volume.soundboard)"
}

func readVolume(_ saved: String) -> PersonVolume? {
    let parts = saved.split(separator: " ")
    guard (3...4).contains(parts.count), let voice = UInt32(parts[1]), let stream = UInt32(parts[2]),
          let soundboard = parts.count == 4 ? UInt32(parts[3]) : normalVolume
    else { return nil }
    switch parts[0] {
    case "true": return PersonVolume(muted: true, voice: voice, stream: stream, soundboard: soundboard)
    case "false": return PersonVolume(muted: false, voice: voice, stream: stream, soundboard: soundboard)
    default: return nil
    }
}

struct Voice: Equatable {
    let speaking: Bool
    let muted: Bool
    let deafened: Bool
    let camera: Bool
    let screenShare: Bool
}

struct Tile: Equatable, Identifiable {
    let key: String
    let device: String
    let userId: String
    let name: String
    let avatar: MediaRef?
    let voice: Voice?
    let feed: String?
    let screen: Bool
    let own: Bool
    var sound: String?

    var id: String { key }
}

struct TileGrid: Equatable {
    let columns: Int
    let rows: Int
}

func voiceOf(_ devices: [CallParticipant]) -> Voice? {
    guard !devices.isEmpty else { return nil }
    return Voice(
        speaking: devices.contains(where: \.speaking),
        muted: devices.allSatisfy(\.muted),
        deafened: devices.allSatisfy(\.deafened),
        camera: devices.contains(where: \.camera),
        screenShare: devices.contains(where: \.screenShare)
    )
}

func screenKey(_ device: String) -> String { "screen:\(device)" }

func tiles(_ state: CallState) -> [Tile] {
    let people = state.participants.map { person in
        Tile(
            key: "device:\(person.device)", device: person.device, userId: person.userId, name: person.name,
            avatar: person.avatar, voice: voiceOf([person]),
            feed: state.videos.first { !$0.isScreen() && $0.device() == person.device }?.id(),
            screen: false, own: person.own, sound: person.sound
        )
    }
    let screens = state.videos.filter { $0.isScreen() && !$0.isOwn() }.map { feed in
        Tile(
            key: screenKey(feed.device()), device: feed.device(), userId: feed.userId(), name: feed.name(),
            avatar: state.participants.first { $0.device == feed.device() }?.avatar,
            voice: nil, feed: feed.id(), screen: true, own: false
        )
    }
    let watched = Set(screens.map(\.device))
    let offered = state.participants
        .filter { $0.screenShare && !$0.own && !watched.contains($0.device) }
        .map { person in
            Tile(
                key: screenKey(person.device), device: person.device, userId: person.userId, name: person.name,
                avatar: person.avatar, voice: nil, feed: nil, screen: true, own: false
            )
        }
    return people + screens + offered
}

func gridFor(_ count: Int, width: CGFloat, height: CGFloat) -> TileGrid {
    let total = max(count, 1)
    let options = (1...total).map { TileGrid(columns: $0, rows: (total + $0 - 1) / $0) }
    return options.max { score($0, width, height) < score($1, width, height) } ?? TileGrid(columns: 1, rows: 1)
}

private func score(_ grid: TileGrid, _ width: CGFloat, _ height: CGFloat) -> CGFloat {
    let tileWidth = width / CGFloat(grid.columns)
    let tileHeight = height / CGFloat(grid.rows)
    return min(tileWidth, tileHeight) / max(max(tileWidth, tileHeight), 1) * tileWidth * tileHeight
}

func callLength(_ seconds: Int) -> String {
    let rest = String(format: "%02d", seconds % 60)
    let minutes = seconds / 60 % 60
    let hours = seconds / 3600
    return hours > 0 ? "\(hours):\(String(format: "%02d", minutes)):\(rest)" : "\(minutes):\(rest)"
}

func callLabel(_ call: IncomingCall) -> String { call.video ? "Incoming video call" : "Incoming call" }
