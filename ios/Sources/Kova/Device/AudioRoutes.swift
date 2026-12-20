import AVFoundation
import SwiftUI

enum RouteKind { case bluetooth, wired, earpiece, speaker }

struct AudioRoute: Identifiable, Equatable {
    let kind: RouteKind
    let name: String
    let port: AVAudioSessionPortDescription?

    var id: String { port?.uid ?? "\(kind)" }
}

@MainActor @Observable
final class AudioRoutes {
    private(set) var routes: [AudioRoute] = []
    private(set) var chosen: RouteKind?
    @ObservationIgnored private var watching: [NSObjectProtocol] = []
    @ObservationIgnored private let interrupted: (Bool) -> Void

    init(interrupted: @escaping (Bool) -> Void) { self.interrupted = interrupted }

    func start(loud: Bool) {
        let session = AVAudioSession.sharedInstance()
        try? SoundSession.begin(.call)
        if loud { try? session.overrideOutputAudioPort(.speaker) }
        let center = NotificationCenter.default
        watching = [
            center.addObserver(forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.refresh() }
            },
            center.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: .main) { [weak self] note in
                let kind = (note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt)
                    .flatMap(AVAudioSession.InterruptionType.init)
                MainActor.assumeIsolated { self?.interrupted(kind == .began) }
            },
        ]
        refresh()
    }

    func stop() {
        watching.forEach(NotificationCenter.default.removeObserver)
        watching = []
        try? AVAudioSession.sharedInstance().overrideOutputAudioPort(.none)
        SoundSession.end(.call)
        routes = []
        chosen = nil
    }

    func choose(_ route: AudioRoute) {
        let session = AVAudioSession.sharedInstance()
        switch route.kind {
        case .speaker:
            try? session.overrideOutputAudioPort(.speaker)
        case .earpiece:
            try? session.overrideOutputAudioPort(.none)
            let builtIn = session.availableInputs?.first { $0.portType == .builtInMic }
            try? session.setPreferredInput(builtIn)
        case .bluetooth, .wired:
            try? session.overrideOutputAudioPort(.none)
            try? session.setPreferredInput(route.port)
        }
        refresh()
    }

    private func refresh() {
        let session = AVAudioSession.sharedInstance()
        var found = [AudioRoute(kind: .earpiece, name: "Earpiece", port: nil), AudioRoute(kind: .speaker, name: "Speaker", port: nil)]
        for port in session.availableInputs ?? [] {
            switch port.portType {
            case .bluetoothHFP, .bluetoothLE: found.append(AudioRoute(kind: .bluetooth, name: port.portName, port: port))
            case .headsetMic, .usbAudio: found.append(AudioRoute(kind: .wired, name: "Headset", port: port))
            default: break
            }
        }
        routes = found
        let output = session.currentRoute.outputs.first?.portType
        chosen = switch output {
        case .builtInSpeaker: .speaker
        case .builtInReceiver: .earpiece
        case .bluetoothA2DP, .bluetoothHFP, .bluetoothLE: .bluetooth
        case .headphones, .headsetMic, .usbAudio: .wired
        default: nil
        }
    }
}
