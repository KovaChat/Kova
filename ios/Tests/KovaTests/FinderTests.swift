import KovaCore
import Testing
@testable import Kova

struct FinderTests {
    private let entries = findable(
        [sampleRoom("old workshop"), sampleRoom("workshop"), sampleRoom("bob", direct: true)],
        [SpaceSummary(id: "space", name: "Workshops", avatar: nil, rooms: ["workshop"])],
        [Person(userId: "@bob:localhost", name: "Bob", avatar: nil), Person(userId: "@eve:x", name: "Eve", avatar: nil)],
        ["@eve:x": "Workmate"]
    )

    @Test func betterMatchesComeFirstAndPeopleYouTalkToShowOnce() {
        #expect(find(entries, "work").map(\.title) == ["workshop", "Workshops", "Workmate", "old workshop"])
        #expect(find(entries, "@bob").map(\.title) == ["bob"])
        #expect(find(entries, "*").map(\.title) == ["Workshops"])
    }
}
