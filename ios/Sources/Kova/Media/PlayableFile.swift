import AVFoundation

private let headerLength = 12
private let quickTimeParts: Set<String> = ["moov", "mdat", "wide", "free", "skip"]

// Downloaded files have no extension, and AVFoundation doesn't look inside to find the format.
func playableAsset(_ file: URL, video: Bool) -> AVURLAsset {
    let reader = try? FileHandle(forReadingFrom: file)
    defer { try? reader?.close() }
    let header = (try? reader?.read(upToCount: headerLength)) ?? Data()
    let options = mediaType(header, video: video).map { [AVURLAssetOverrideMIMETypeKey: $0] }
    return AVURLAsset(url: file, options: options)
}

func mediaType(_ header: Data, video: Bool) -> String? {
    let bytes = [UInt8](header)
    guard bytes.count >= headerLength else { return nil }
    func text(_ range: Range<Int>) -> String { String(decoding: bytes[range], as: UTF8.self) }
    let kind = video ? "video" : "audio"
    if text(4..<8) == "ftyp" { return text(8..<12) == "qt  " ? "video/quicktime" : "\(kind)/mp4" }
    if quickTimeParts.contains(text(4..<8)) { return "video/quicktime" }
    switch text(0..<4) {
    case "OggS": return "\(kind)/ogg"
    case "RIFF": return text(8..<12) == "WAVE" ? "audio/wav" : nil
    case "fLaC": return "audio/flac"
    case "caff": return "audio/x-caf"
    case "FORM": return "audio/aiff"
    case "#!AM": return "audio/amr"
    default: break
    }
    if bytes.starts(with: [0x1a, 0x45, 0xdf, 0xa3]) { return "\(kind)/webm" }
    if text(0..<3) == "ID3" { return "audio/mpeg" }
    guard bytes[0] == 0xff, bytes[1] & 0xe0 == 0xe0 else { return nil }
    return bytes[1] & 0xf6 == 0xf0 ? "audio/aac" : "audio/mpeg"
}
