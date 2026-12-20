import AVFoundation
import KovaCore
import SwiftUI

private let folder = "uploads"
private let previewSize = 160
private let thumbnailSize = CGSize(width: 800, height: 600)
private let jpegQuality: CGFloat = 0.8

struct Pending: Identifiable {
    let id: Int
    var name: String
    var size: UInt64?
    var preview: UIImage?
    var file: URL?
    var details: MediaDetails?
    var personalData: PersonalData?
}

@MainActor @Observable
final class PendingFiles {
    private(set) var files: [Pending] = []
    @ObservationIgnored private let onError: (String) -> Void
    @ObservationIgnored private var next = 0

    init(onError: @escaping (String) -> Void) { self.onError = onError }

    var ready: Bool { files.allSatisfy { $0.file != nil } }

    var personal: PersonalFiles? { PersonalFiles(files.map(\.personalData)) }

    static func clear() {
        let manager = FileManager.default
        guard let caches = manager.urls(for: .cachesDirectory, in: .userDomainMask).first else { return }
        try? manager.removeItem(at: caches.appendingPathComponent(folder))
    }

    func add(_ addresses: [URL]) {
        for address in addresses { add(address) }
    }

    func add(_ address: URL) {
        next += 1
        let id = next
        files.append(Pending(id: id, name: "Reading the file"))
        Task {
            let read = await readFile(id, address)
            guard let index = files.firstIndex(where: { $0.id == id }) else {
                if let file = read?.file { try? FileManager.default.removeItem(at: file) }
                return
            }
            if let read {
                files[index] = read
            } else {
                files.remove(at: index)
                onError("Couldn't read that file.")
            }
        }
    }

    func remove(_ pending: Pending) {
        files.removeAll { $0.id == pending.id }
        if let file = pending.file { try? FileManager.default.removeItem(at: file) }
    }

    func take() -> [(UploadSource, MediaDetails?)] {
        let taken = files.compactMap { pending in
            pending.file.map { (UploadSource.path(value: $0.path), pending.details) }
        }
        files = []
        return taken
    }
}

private func readFile(_ id: Int, _ address: URL) async -> Pending? {
    let accessed = address.startAccessingSecurityScopedResource()
    defer { if accessed { address.stopAccessingSecurityScopedResource() } }
    let manager = FileManager.default
    guard let caches = manager.urls(for: .cachesDirectory, in: .userDomainMask).first else { return nil }
    let place = caches.appendingPathComponent("\(folder)/\(id)-\(UUID().uuidString.prefix(8))", isDirectory: true)
    let file = place.appendingPathComponent(safeName(address.lastPathComponent))
    do {
        try manager.createDirectory(at: place, withIntermediateDirectories: true)
        try manager.copyItem(at: address, to: file)
    } catch {
        return nil
    }
    let size = (try? manager.attributesOfItem(atPath: file.path)[.size] as? NSNumber)?.uint64Value
    let type = UTType(filenameExtension: file.pathExtension)
    var pending = Pending(id: id, name: file.lastPathComponent, size: size, file: file)
    pending.personalData = await examine(file)
    if type?.conforms(to: .movie) == true, let video = await probe(file) {
        pending.details = video.details
        pending.preview = video.frame
    } else if type?.conforms(to: .image) == true, let data = try? Data(contentsOf: file) {
        pending.preview = decodeSmall(data, size: previewSize)?.still
    }
    return pending
}

private func probe(_ file: URL) async -> (details: MediaDetails, frame: UIImage?)? {
    let asset = AVURLAsset(url: file)
    guard let track = try? await asset.loadTracks(withMediaType: .video).first,
          let (natural, transform) = try? await track.load(.naturalSize, .preferredTransform)
    else { return nil }
    let generator = AVAssetImageGenerator(asset: asset)
    generator.appliesPreferredTrackTransform = true
    generator.maximumSize = thumbnailSize
    let frame = try? await generator.image(at: .zero).image
    let turned = natural.applying(transform)
    let length = (try? await asset.load(.duration))?.seconds ?? 0
    let duration = length.isFinite ? UInt64(max(length, 0) * 1000) : 0
    let image = frame.map { UIImage(cgImage: $0) }
    let thumbnail = image.flatMap { picture in
        picture.jpegData(compressionQuality: jpegQuality).map {
            VideoThumbnail(jpeg: $0, width: UInt32(picture.size.width), height: UInt32(picture.size.height))
        }
    }
    let details = MediaDetails.video(
        width: UInt32(abs(turned.width)), height: UInt32(abs(turned.height)),
        durationMs: duration, thumbnail: thumbnail
    )
    return (details, image)
}

struct PendingStrip: View {
    let files: PendingFiles
    private let cardWidth: CGFloat = 220
    private let previewSide: CGFloat = 48

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: Sizes.gap) {
                ForEach(files.files) { pending in
                    HStack(spacing: 0) {
                        Group {
                            if let preview = pending.preview {
                                Image(uiImage: preview).resizable().scaledToFill()
                            } else {
                                Glyph(Icons.file)
                            }
                        }
                        .frame(width: previewSide, height: previewSide)
                        .clipped()
                        VStack(alignment: .leading, spacing: 0) {
                            Line(pending.name, style: .label, color: Palette.text)
                            Line(sizeLabel(pending.size), style: .small)
                        }
                        .padding(.leading, Sizes.gap)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        IconButton(Icons.close, "Remove \(pending.name)") { files.remove(pending) }
                    }
                    .frame(width: cardWidth)
                    .background(Palette.selected, in: Shapes.small)
                }
            }
            .padding(Sizes.gap)
        }
    }
}
