import Foundation
import KovaCore
import Testing
@testable import Kova

private let hourMs: UInt64 = 3_600_000

struct SpecGapTests {
    @Test(arguments: [("2026-03-29", 23), ("2026-03-30", 24), ("2026-10-25", 25)])
    func aDayLastsFromMidnightToMidnightAlsoWhenTheClockChanges(day: String, hours: UInt64) throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try #require(TimeZone(identifier: "Europe/Brussels"))
        let parts = day.split(separator: "-").compactMap { Int($0) }
        let components = DateComponents(year: parts[0], month: parts[1], day: parts[2], hour: 12)
        let noon = try #require(calendar.date(from: components))
        let range = try #require(dayRange(of: noon, in: calendar))
        #expect(range.upperBound - range.lowerBound == hours * hourMs)
        #expect(range.contains(UInt64(noon.timeIntervalSince1970 * 1000)))
    }

    @Test func theTimeLeftOfACodeCountsInMinutesAndSeconds() {
        #expect(codeTimeLeft(92.4) == "Works once, for 1:32 more.")
        #expect(codeTimeLeft(-3) == "Works once, for 0:00 more.")
    }

    @Test func theAddressThatGetsEmailsComesBeforeTheChosenOne() {
        let emails = { (on: String?) in ["a", "b", "c"].map { EmailAddress(address: $0, on: $0 == on) } }
        #expect(currentEmail(emails("c"), chosen: "b")?.address == "c")
        #expect(currentEmail(emails(nil), chosen: "b")?.address == "b")
        #expect(currentEmail(emails(nil), chosen: "gone")?.address == "a")
        #expect(currentEmail([], chosen: nil) == nil)
    }

    @Test func anInviteGoesToAnEmailAddressOrAPhoneNumber() {
        #expect(InviteContact("bob@example.org") == .email("bob@example.org"))
        #expect(InviteContact("+32 470 12 34 56") == .phone("+32470123456"))
        #expect(InviteContact("@bob:example.org") == nil)
    }
}
