import Foundation
import Testing
@testable import Kova

struct AudioTests {
    private func header(_ text: String, _ rest: [UInt8] = []) -> Data {
        var data = Data(text.utf8) + rest
        data.append(contentsOf: [UInt8](repeating: 0, count: max(12 - data.count, 0)))
        return data
    }

    @Test func theFormatComesFromTheFirstBytes() {
        let mp4 = Data([0, 0, 0, 24]) + Data("ftypM4A ".utf8)
        #expect(mediaType(mp4, video: false) == "audio/mp4")
        #expect(mediaType(mp4, video: true) == "video/mp4")
        #expect(mediaType(Data([0, 0, 0, 20]) + Data("ftypqt  ".utf8), video: true) == "video/quicktime")
        #expect(mediaType(header("OggS"), video: false) == "audio/ogg")
        #expect(mediaType(header("RIFF\0\0\0\0WAVE"), video: false) == "audio/wav")
        #expect(mediaType(header("ID3"), video: false) == "audio/mpeg")
        #expect(mediaType(header("", [0xff, 0xfb]), video: false) == "audio/mpeg")
        #expect(mediaType(header("", [0xff, 0xf1]), video: false) == "audio/aac")
    }

    @Test func unknownAndShortFilesHaveNoFormat() {
        #expect(mediaType(Data(), video: false) == nil)
        #expect(mediaType(Data("OggS".utf8), video: false) == nil)
        #expect(mediaType(header("hello"), video: false) == nil)
    }
}
