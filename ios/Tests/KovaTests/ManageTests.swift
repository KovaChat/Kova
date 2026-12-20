import KovaCore
import Testing
@testable import Kova

struct ManageTests {
    @Test func allowingOneServerKeepsYourOwnAndRemovingAllBringsEveryoneBack() throws {
        let open = ServerAccess(allowed: ["*"], denied: [], allowIpAddresses: false)
        let one = try #require(open.with(" Matrix.org ", allow: true, own: "localhost"))
        #expect(one.allowed == ["localhost", "matrix.org"])
        #expect(one.with("@bob:evil", allow: false, own: "localhost") == nil)
        #expect(one.without("localhost", allow: true).without("matrix.org", allow: true).allowed == ["*"])
    }

    @Test func rolesNeedAFreeNameAndLevel() {
        let known = [CustomRole(name: "Helper", level: 25)]
        #expect(roleProblem("Guide", "30", known) == nil)
        #expect(roleProblem("helper", "30", known) == "Another role already has this name.")
        #expect(roleProblem("Guide", "100", known) == "The level must be between 1 and 99.")
    }

    @Test func onlyWholeEmailAddressesCount() {
        #expect(emailIn("bob@example.org") == "bob@example.org")
        for typed in ["bob", "@bob:example.org", "bob@example", "bob@.org", "a b@c.org"] {
            #expect(emailIn(typed) == nil, "\(typed)")
        }
    }

    @Test func creatorsAreWholeMatrixIds() {
        #expect(isUserId("@a:x"))
        for typed in ["bob", "@bob", "@:x", "@bob:"] {
            #expect(!isUserId(typed), "\(typed)")
        }
    }
}
