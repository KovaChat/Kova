import Testing
@testable import Kova

struct QueryTests {
    @Test func filtersAndWordsAreToldApart() {
        let typed = "Lunch from:@bob:localhost in:#General has:image has:LINK "
            + "before:2026-12-01 after:never Plan"
        let expected = Query(
            terms: ["lunch", "after:never", "plan"],
            from: ["bob:localhost"],
            rooms: ["General"],
            hasImage: true,
            hasLink: true,
            before: Day(year: 2026, month: 12, day: 1)
        )
        #expect(parseQuery(typed) == expected)
    }

    @Test func quotesKeepWordsTogetherAndUnfinishedFiltersAreIgnored() {
        let query = parseQuery("in:\"Old Workshop\" \"lunch plans\" from:")
        #expect(query == Query(terms: ["lunch plans"], rooms: ["Old Workshop"]))
        #expect(parseQuery("  has: ").isEmpty)
    }
}
