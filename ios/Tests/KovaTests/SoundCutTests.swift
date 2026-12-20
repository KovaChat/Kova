import Testing
@testable import Kova

struct SoundCutTests {
    @Test func aLongFileStartsWithTheFirstFifteenSeconds() {
        let long = SoundCut(duration: 60_000)
        #expect(long.start == 0 && long.end == 15_000)
        #expect(SoundCut(duration: 3_400).end == 3_400)
    }

    @Test func aHandleKeepsTheLengthBetweenTheLimits() {
        let cut = SoundCut(duration: 60_000).moved(.whole, by: 10_000)
        #expect(cut.moved(.start, by: -9_000).start == 10_000)
        #expect(cut.moved(.end, by: 3_000).end == 25_000)
        #expect(cut.moved(.start, by: 90_000).length == 200)
        #expect(cut.moved(.end, by: -90_000).length == 200)
        let tiny = SoundCut(duration: 120)
        #expect(tiny.moved(.start, by: 90) == tiny && tiny.moved(.end, by: -90) == tiny)
    }

    @Test func movingThePartKeepsItsLength() {
        let cut = SoundCut(duration: 60_000).moved(.end, by: -5_000)
        #expect(cut.moved(.whole, by: 100_000).start == 20_000)
        #expect(cut.moved(.whole, by: 100_000).end == 30_000)
        #expect(cut.moved(.whole, by: 7_000).moved(.whole, by: -100_000) == cut)
    }

    @Test func theWindowTakesTheChosenPartAlong() {
        let cut = SoundCut(duration: 60_000).moved(.whole, by: 5_000)
        let later = cut.looking(at: 40_000)
        #expect(later.window == 25_000 && later.start == 30_000 && later.length == cut.length)
        #expect(cut.looking(at: 90_000).window == 30_000)
        #expect(later.looking(at: 0) == cut)
        #expect(!SoundCut(duration: 30_000).windowed)
    }

    @Test func eachBarIsTheLoudestOfItsGroup() {
        let peaks: [Float] = [0.1, 0.9, 0.2, 0.3, 0, 0.5]
        #expect(grouped(peaks[...], into: 3) == [0.9, 0.3, 0.5])
        #expect(grouped(peaks[2...], into: 2) == [0.3, 0.5])
        #expect(grouped([], into: 4).isEmpty)
    }

    @Test func aTouchTakesTheNearestHandle() {
        let at = { (x: Double) in cutPart(at: x, start: 100, end: 200, touch: 44) }
        #expect(at(80) == .start && at(105) == .start)
        #expect(at(150) == .whole && at(20) == .whole)
        #expect(at(195) == .end && at(230) == .end)
        #expect(cutPart(at: 108, start: 100, end: 117, touch: 44) == .whole)
    }

    @Test func lengthsShowTenthsOfASecond() {
        #expect(soundLength(3_449) == "3.4 s")
        #expect(soundLength(15_000) == "15.0 s")
    }
}
