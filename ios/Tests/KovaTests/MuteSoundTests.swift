import Testing
@testable import Kova

struct MuteSoundTests {
    @Test(arguments: [false, true], [false, true])
    func eachChoiceSoundsOnceWhateverTheOtherOneIs(on: Bool, other: Bool) {
        var asked = AskedSound(muted: on)
        #expect(asked.answer(muted: !on, deafened: other) == nil)
        #expect(asked.answer(muted: on, deafened: other) == (on ? .mute : .unmute))
        #expect(asked.answer(muted: on, deafened: other) == nil)
        asked = AskedSound(deafened: on)
        #expect(asked.answer(muted: other, deafened: !on) == nil)
        #expect(asked.answer(muted: other, deafened: on) == (on ? .deafen : .undeafen))
        #expect(asked.answer(muted: other, deafened: on) == nil)
    }

    @Test func twoQuickChoicesBothSound() {
        var asked = AskedSound(muted: true, deafened: true)
        #expect(asked.answer(muted: true, deafened: false) == .mute)
        #expect(asked.answer(muted: true, deafened: true) == .deafen)
    }

    @Test(arguments: [false, true], [false, true])
    func changesNobodyAskedForAreSilent(muted: Bool, deafened: Bool) {
        var asked = AskedSound()
        #expect(asked.answer(muted: muted, deafened: deafened) == nil)
    }
}
