import Testing
@testable import Kova

struct PickerTests {
    @Test func emojiThePhoneCanNotDrawAreHidden() {
        #expect(isDrawn("😀"))
        #expect(isDrawn("👩‍👩‍👧"))
        #expect(!isDrawn("\u{E000}"))
        #expect(!isDrawn("ab"))
    }
}
