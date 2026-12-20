import KovaCore
import Testing
@testable import Kova

struct PersonalFilesTests {
    private func data(_ location: Bool, _ identity: Bool, _ removable: Bool = true) -> PersonalData {
        PersonalData(location: location, identity: identity, removable: removable)
    }

    @Test func filesWithoutFindingsNeedNoQuestion() {
        #expect(PersonalFiles([]) == nil)
        #expect(PersonalFiles([nil, nil]) == nil)
    }

    @Test func findingsAddUpAndOneFileCanBlockRemoving() throws {
        let files = try #require(PersonalFiles([nil, data(true, false), data(false, true, false)]))
        #expect(files.data == data(true, true, false))
        #expect(files.count == 2)
    }

    @Test func theTextFitsWhatWasFound() throws {
        let one = try #require(PersonalFiles([data(true, true), nil]))
        #expect(one.title == "This file contains location data")
        #expect(one.hint(directly: false) == "Everybody in the room can find out where it was taken.")
        #expect(one.hint(directly: true) == "Whoever gets it can find out where it was taken.")
        let several = try #require(PersonalFiles([data(false, true), data(false, true, false)]))
        #expect(several.title == "These files contain personal data")
        #expect(
            several.hint(directly: true)
                == "They hold a name or a serial number that can lead back to you. Kova can't remove it."
        )
    }
}
