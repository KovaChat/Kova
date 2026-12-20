import AudioToolbox
import AVFoundation
import KovaCore
import SwiftUI

private let ringEvery = Duration.seconds(2)
private let ringsPerTune = 8

@MainActor @Observable
final class CallDevice {
    @ObservationIgnored private let client: Client
    @ObservationIgnored let activities = LiveActivities()
    @ObservationIgnored private let sound = CallSound()
    @ObservationIgnored private lazy var camera = CallCamera { [weak self] in
        Task { @MainActor in self?.client.setCamera(on: false) }
    }
    let routes: AudioRoutes
    private(set) var front = true
    var active: Bool { running != nil }
    @ObservationIgnored private var running: CallState?
    @ObservationIgnored private var deafened = false
    @ObservationIgnored private var deafenedHere = false
    @ObservationIgnored private var ringing: Task<Void, Never>?

    init(_ client: Client) {
        self.client = client
        var interrupted: (Bool) -> Void = { _ in }
        routes = AudioRoutes { interrupted($0) }
        interrupted = { [weak self] lost in self?.interrupted(lost) }
    }

    func update(_ state: CallState?) {
        let before = running
        guard let state else {
            if before != nil { end() }
            return
        }
        deafened = state.deafened
        running = state
        if before == nil {
            routes.start(loud: state.camera)
            sound.start(microphone: AVAudioApplication.shared.recordPermission == .granted)
        }
        if state.camera != (before?.camera == true) {
            if state.camera { camera.start(front: front) } else { camera.stop() }
        }
        watchEar()
    }

    func flipCamera() {
        front.toggle()
        if running?.camera == true { camera.start(front: front) }
    }

    func microphoneAllowed() {
        guard running != nil else { return }
        sound.stop()
        sound.start(microphone: true)
    }

    func ring(_ call: IncomingCall?, visible: Bool) {
        ringing?.cancel()
        ringing = nil
        MessageNotifications.ringing(visible ? nil : call)
        guard let call, !call.silent, visible else { return }
        ringing = Task {
            var tune = SystemSoundID(0)
            if let file = Bundle.main.url(forResource: "Ringtone", withExtension: "wav") {
                AudioServicesCreateSystemSoundID(file as CFURL, &tune)
            }
            var rings = 0
            while !Task.isCancelled {
                if rings % ringsPerTune == 0 { AudioServicesPlaySystemSound(tune) }
                AudioServicesPlayAlertSound(SystemSoundID(kSystemSoundID_Vibrate))
                rings += 1
                try? await Task.sleep(for: ringEvery)
            }
            AudioServicesDisposeSystemSoundID(tune)
        }
    }

    private func end() {
        running = nil
        deafenedHere = false
        camera.stop()
        sound.stop()
        routes.stop()
        UIDevice.current.isProximityMonitoringEnabled = false
    }

    private func watchEar() {
        UIDevice.current.isProximityMonitoringEnabled = running?.camera == false && routes.chosen == .earpiece
    }

    private func interrupted(_ lost: Bool) {
        if lost && !deafened {
            deafenedHere = true
            client.setDeafened(deafened: true)
        } else if !lost && deafenedHere {
            deafenedHere = false
            client.setDeafened(deafened: false)
        }
    }
}

@MainActor @Observable
final class DeviceEvents {
    @ObservationIgnored private unowned let state: AppState
    let calls: CallDevice
    private(set) var incoming: IncomingCall?
    @ObservationIgnored private var visible = true

    init(_ state: AppState) {
        self.state = state
        calls = CallDevice(state.client)
        MessageNotifications.register()
        PendingFiles.clear()
    }

    func appShown() {
        visible = true
        calls.ring(incoming, visible: true)
    }

    func handle(_ event: Event, visible: Bool) {
        self.visible = visible
        switch event {
        case .call(let value):
            if calls.active != (value != nil) { state.player.pause() }
            calls.update(value)
            state.keepScreenOn()
            calls.activities.call(value, room: value.map { state.placeName($0.roomId) } ?? "", startedAt: state.call.startedAt)
        case .incomingCall(let value):
            incoming = value.map { call in
                var named = call
                named.name = state.people.name(call.userId, call.name)
                return named
            }
            calls.ring(incoming, visible: visible)
        case .notification(let direct, let roomId, let senderId, let senderName, let roomName, let body, _, let threadId, let quiet, let invite):
            guard !visible || state.chat?.room.id != roomId else { return }
            MessageNotifications.post(
                direct: direct, roomId: roomId, threadId: threadId,
                senderName: state.people.name(senderId, senderName), roomName: roomName, body: body,
                quiet: quiet, invite: invite, writable: state.rooms.room(roomId)?.writable != false
            )
        case .transfer(let value):
            state.keepScreenOn()
            state.announce(value, visible: visible)
        case .loggedOut, .sessionEnded: MessageNotifications.clearAll()
        default: break
        }
    }
}
