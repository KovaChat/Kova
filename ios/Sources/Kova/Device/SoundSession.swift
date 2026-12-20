import AVFoundation

@MainActor
enum SoundSession {
    enum Use: Int { case play, record, call }

    private static var current: Use?

    // A more important use keeps the session, and the other sound goes through it.
    static func begin(_ use: Use) throws {
        if let current, current.rawValue > use.rawValue { return }
        current = use
        let session = AVAudioSession.sharedInstance()
        switch use {
        case .play: try session.setCategory(.playback, mode: .default)
        case .record:
            try session.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetoothHFP])
        case .call:
            try session.setCategory(.playAndRecord, mode: .voiceChat, options: [.allowBluetoothHFP, .allowBluetoothA2DP])
        }
        try session.setActive(true)
    }

    static func end(_ use: Use) {
        guard current == use else { return }
        current = nil
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}
