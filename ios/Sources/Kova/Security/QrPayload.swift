import Foundation

private let alphanumerics = Array("0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:".utf8)
private let modeBits = 4

private enum Mode: Int {
    case end = 0, numeric = 1, alphanumeric = 2, byte = 4, eci = 7

    func countBits(_ version: Int) -> Int {
        let size = version < 10 ? 0 : version < 27 ? 1 : 2
        switch self {
        case .numeric: return [10, 12, 14][size]
        case .alphanumeric: return [9, 11, 13][size]
        default: return [8, 16, 16][size]
        }
    }
}

private struct BitReader {
    let bytes: [UInt8]
    var position = 0

    mutating func read(_ count: Int) -> Int? {
        guard count > 0, position + count <= bytes.count * 8 else { return nil }
        var value = 0
        for _ in 0..<count {
            let bit = (bytes[position / 8] >> (7 - UInt8(position % 8))) & 1
            value = value << 1 | Int(bit)
            position += 1
        }
        return value
    }
}

func qrPayload(_ codewords: Data, version: Int) -> Data? {
    var reader = BitReader(bytes: Array(codewords))
    var found = Data()
    while let raw = reader.read(modeBits) {
        guard let mode = Mode(rawValue: raw) else { return nil }
        switch mode {
        case .end: return found
        case .eci:
            guard let first = reader.read(8) else { return nil }
            let extra = first & 0x80 == 0 ? 0 : first & 0x40 == 0 ? 8 : 16
            if extra > 0, reader.read(extra) == nil { return nil }
        case .byte:
            guard let count = reader.read(mode.countBits(version)) else { return nil }
            for _ in 0..<count {
                guard let byte = reader.read(8) else { return nil }
                found.append(UInt8(byte))
            }
        case .numeric:
            guard var left = reader.read(mode.countBits(version)) else { return nil }
            while left > 0 {
                let digits = min(left, 3)
                guard let value = reader.read([0, 4, 7, 10][digits]) else { return nil }
                found.append(contentsOf: Array(String(format: "%0\(digits)d", value).utf8))
                left -= digits
            }
        case .alphanumeric:
            guard var left = reader.read(mode.countBits(version)) else { return nil }
            while left > 0 {
                let pair = left >= 2
                guard let value = reader.read(pair ? 11 : 6) else { return nil }
                let letters = pair ? [value / 45, value % 45] : [value]
                guard letters.allSatisfy({ $0 < alphanumerics.count }) else { return nil }
                found.append(contentsOf: letters.map { alphanumerics[$0] })
                left -= letters.count
            }
        }
    }
    return found
}
