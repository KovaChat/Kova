import Foundation
import Testing
@testable import Kova

struct QrPayloadTests {
    private func bytes(_ bits: String) -> Data {
        let padded = bits + String(repeating: "0", count: (8 - bits.count % 8) % 8)
        var data = Data()
        var index = padded.startIndex
        while index < padded.endIndex {
            let next = padded.index(index, offsetBy: 8)
            data.append(UInt8(padded[index..<next], radix: 2) ?? 0)
            index = next
        }
        return data
    }

    @Test func byteSegmentsGiveTheirRawBytes() {
        let small = bytes("0100" + "00000010" + "11111111" + "00000000" + "0000")
        #expect(qrPayload(small, version: 1) == Data([0xff, 0x00]))
        let large = bytes("0100" + "0000000000000001" + "10101010" + "0000")
        #expect(qrPayload(large, version: 10) == Data([0xaa]))
    }

    @Test func textSegmentsAndEciAreRead() {
        let numeric = "0001" + "0000000100" + "0001111011" + "0100"
        let alphanumeric = "0010" + "000000011" + "00111001110" + "101001"
        let eci = "0111" + "00011010"
        let code = bytes(eci + numeric + alphanumeric + "0000")
        #expect(qrPayload(code, version: 1) == Data("1234AC-".utf8))
    }

    @Test func unknownModesAreRefused() {
        #expect(qrPayload(bytes("1111" + "00000000"), version: 1) == nil)
    }
}
