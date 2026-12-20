import Photos
import PhotosUI
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

private let uploadsFolder = "uploads"
private let sharedFolder = "shared"
private let longestName = 120
private let forbidden = Set("/\\:*?\"<>|")

enum Saved {
    case done, cancelled, failed, denied
}

func safeName(_ name: String) -> String {
    let kept = String(name.map { letter in
        let control = letter.unicodeScalars.contains { $0.properties.generalCategory == .control }
        return forbidden.contains(letter) || control ? "_" : letter
    })
    let shown = String(kept.trimmed.drop { $0 == "." }.suffix(longestName))
    return shown.isEmpty ? "file" : shown
}

private func cacheFolder(_ name: String) -> URL? {
    FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?
        .appendingPathComponent(name, isDirectory: true)
}

private func freshUploadFolder() -> URL? {
    guard let folder = cacheFolder(uploadsFolder)?
        .appendingPathComponent(UUID().uuidString, isDirectory: true)
    else { return nil }
    do {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    } catch {
        return nil
    }
}

func copyForUpload(_ url: URL) async -> String? {
    await Task.detached(priority: .userInitiated) {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        guard let folder = freshUploadFolder() else { return nil }
        let target = folder.appendingPathComponent(safeName(url.lastPathComponent))
        do {
            try FileManager.default.copyItem(at: url, to: target)
            return target.path
        } catch {
            return nil
        }
    }.value
}

func copyForUpload(_ data: Data, name: String) async -> String? {
    await Task.detached(priority: .userInitiated) {
        guard let folder = freshUploadFolder() else { return nil }
        let target = folder.appendingPathComponent(safeName(name))
        do {
            try data.write(to: target, options: .atomic)
            return target.path
        } catch {
            return nil
        }
    }.value
}

func copyForUpload(_ item: PhotosPickerItem) async -> String? {
    guard let data = try? await item.loadTransferable(type: Data.self) else { return nil }
    let ending = item.supportedContentTypes.first?.preferredFilenameExtension ?? "jpg"
    return await copyForUpload(data, name: "picture.\(ending)")
}

private func offer(_ file: URL, _ name: String) async -> URL? {
    await Task.detached(priority: .userInitiated) {
        let manager = FileManager.default
        guard let folder = cacheFolder(sharedFolder) else { return nil }
        let copy = folder.appendingPathComponent(safeName(name))
        do {
            try manager.createDirectory(at: folder, withIntermediateDirectories: true)
            if manager.fileExists(atPath: copy.path) { try manager.removeItem(at: copy) }
            try manager.copyItem(at: file, to: copy)
            return copy
        } catch {
            return nil
        }
    }.value
}

func forgetShared() async {
    await Task.detached(priority: .utility) {
        if let folder = cacheFolder(sharedFolder) { try? FileManager.default.removeItem(at: folder) }
    }.value
}

@MainActor
func saveForUser(_ file: URL, _ name: String) async -> Saved {
    guard let copy = await offer(file, name) else { return .failed }
    let type = UTType(filenameExtension: copy.pathExtension)
    if let type, type.conforms(to: .image) || type.conforms(to: .movie) {
        return await saveToPhotos(copy, video: type.conforms(to: .movie))
    }
    return await exportFile(copy)
}

private func saveToPhotos(_ file: URL, video: Bool) async -> Saved {
    let allowed = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
    guard allowed == .authorized || allowed == .limited else { return .denied }
    do {
        try await PHPhotoLibrary.shared().performChanges {
            PHAssetCreationRequest.forAsset()
                .addResource(with: video ? .video : .photo, fileURL: file, options: nil)
        }
        return .done
    } catch {
        return .failed
    }
}

@MainActor
func exportFile(_ file: URL) async -> Saved {
    await withCheckedContinuation { finished in
        let picker = UIDocumentPickerViewController(forExporting: [file], asCopy: true)
        let watcher = ExportWatcher { finished.resume(returning: $0 ? .done : .cancelled) }
        picker.delegate = watcher
        ExportWatcher.current = watcher
        if !present(picker) { watcher.finish(false) }
    }
}

@MainActor
func share(_ file: URL, _ name: String) async -> Bool {
    guard let copy = await offer(file, name) else { return false }
    return share(copy)
}

@MainActor
func share(_ file: URL) -> Bool {
    present(UIActivityViewController(activityItems: [file], applicationActivities: nil))
}

@MainActor
func openElsewhere(_ file: URL, _ name: String) async -> Bool {
    guard let copy = await offer(file, name) else { return false }
    return preview(copy)
}

@MainActor
func preview(_ file: URL) -> Bool {
    guard QLPreviewController.canPreview(file as NSURL) else { return false }
    let source = PreviewSource(file)
    let preview = QLPreviewController()
    preview.dataSource = source
    PreviewSource.current = source
    return present(preview)
}

@MainActor
func topController() -> UIViewController? {
    let windows = UIApplication.shared.connectedScenes
        .compactMap { $0 as? UIWindowScene }
        .flatMap(\.windows)
    var top = (windows.first { $0.isKeyWindow } ?? windows.first)?.rootViewController
    while let next = top?.presentedViewController, !next.isBeingDismissed { top = next }
    return top
}

@MainActor
private func present(_ controller: UIViewController) -> Bool {
    guard let top = topController() else { return false }
    if let popover = controller.popoverPresentationController {
        popover.sourceView = top.view
        popover.sourceRect = CGRect(x: top.view.bounds.midX, y: top.view.bounds.midY, width: 0, height: 0)
        popover.permittedArrowDirections = []
    }
    top.present(controller, animated: Motion.on)
    return true
}

@MainActor
private final class ExportWatcher: NSObject, UIDocumentPickerDelegate {
    static var current: ExportWatcher?
    private var done: ((Bool) -> Void)?

    init(_ done: @escaping (Bool) -> Void) { self.done = done }

    func finish(_ saved: Bool) {
        done?(saved)
        done = nil
        if Self.current === self { Self.current = nil }
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        finish(true)
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) { finish(false) }
}

private final class PreviewSource: NSObject, QLPreviewControllerDataSource {
    @MainActor static var current: PreviewSource?
    private let file: URL

    init(_ file: URL) { self.file = file }

    func numberOfPreviewItems(in controller: QLPreviewController) -> Int { 1 }

    func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> QLPreviewItem {
        file as NSURL
    }
}
