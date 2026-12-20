import AVFoundation
import KovaCore

enum MuteSound: String {
    case mute = "Mute", unmute = "Unmute", deafen = "Deafen", undeafen = "Undeafen"
}

// What the user asked for and the call has not done yet. Other devices, a handoff, the
// system or a new call also change the sound, and those changes stay silent.
struct AskedSound {
    var muted: Bool?
    var deafened: Bool?

    mutating func answer(muted: Bool, deafened: Bool) -> MuteSound? {
        let mute = self.muted == muted
        let deafen = self.deafened == deafened
        if mute { self.muted = nil }
        if deafen { self.deafened = nil }
        if deafen { return deafened ? .deafen : .undeafen }
        return mute ? (muted ? .mute : .unmute) : nil
    }
}

// It plays beside the call, so it is also heard by someone who is deafened.
@MainActor
final class MuteSoundPlayer {
    private var player: AVAudioPlayer?

    func play(_ sound: MuteSound) {
        guard let file = Bundle.main.url(forResource: sound.rawValue, withExtension: "wav") else { return }
        player = try? AVAudioPlayer(contentsOf: file)
        player?.play()
    }
}
